use astral_core::lua::codecs::url;
use astral_core::lua::host::regex::{self, CaptureKey, Compiled};
use astral_pluto_vm::{Error, TableRef, Value, Vm};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use std::rc::Rc;

use crate::vm_json::from_json;
use crate::vm_runner::{argument, bytes_of, library, text_of};

const STUBBED_MODULES: [&str; 7] = [
    "pluto:base32",
    "pluto:base58",
    "pluto:crypto",
    "pluto:xml",
    "pluto:bigint",
    "pluto:buffer",
    "pluto:canvas",
];

fn lenient(alphabet: &base64::alphabet::Alphabet) -> GeneralPurpose {
    let config =
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent);
    GeneralPurpose::new(alphabet, config)
}

fn without_whitespace(value: &Value) -> Vec<u8> {
    bytes_of(value)
        .into_iter()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect()
}

fn base64_library(vm: &mut Vm) -> Value {
    let encode = Value::native("encode", |_, arguments| {
        let bytes = bytes_of(&argument(&arguments, 0));

        let encoded = if arguments.get(1).is_none_or(Value::truthy) {
            STANDARD.encode(bytes)
        } else {
            STANDARD_NO_PAD.encode(bytes)
        };

        Ok(vec![Value::str(&encoded)])
    });
    let urlencode = Value::native("urlencode", |_, arguments| {
        let bytes = bytes_of(&argument(&arguments, 0));

        let encoded = if arguments.get(1).is_some_and(Value::truthy) {
            URL_SAFE.encode(bytes)
        } else {
            URL_SAFE_NO_PAD.encode(bytes)
        };

        Ok(vec![Value::str(&encoded)])
    });
    let standard = lenient(&base64::alphabet::STANDARD);
    let decode = Value::native("decode", move |_, arguments| {
        let decoded = standard
            .decode(without_whitespace(&argument(&arguments, 0)))
            .unwrap_or_default();
        Ok(vec![Value::bytes(&decoded)])
    });
    let url = lenient(&base64::alphabet::URL_SAFE);
    let urldecode = Value::native("urldecode", move |_, arguments| {
        let decoded = url
            .decode(without_whitespace(&argument(&arguments, 0)))
            .unwrap_or_default();
        Ok(vec![Value::bytes(&decoded)])
    });
    Value::Table(library(
        vm,
        vec![
            ("encode", encode),
            ("decode", decode),
            ("urlencode", urlencode),
            ("urldecode", urldecode),
        ],
    ))
}

fn url_library(vm: &mut Vm) -> Value {
    let encode = Value::native("encode", |_, arguments| {
        Ok(vec![Value::bytes(&url::encode(&bytes_of(&argument(
            &arguments, 0,
        ))))])
    });
    let decode = Value::native("decode", |_, arguments| {
        Ok(vec![Value::bytes(&url::decode(&bytes_of(&argument(
            &arguments, 0,
        ))))])
    });

    Value::Table(library(vm, vec![("encode", encode), ("decode", decode)]))
}

fn compiled_at(arguments: &[Value]) -> Result<Rc<Compiled>, Error> {
    let target = argument(arguments, 0);

    let source = match target.table() {
        Some(table) => table.borrow().get_str("source"),
        None => target.clone(),
    };

    if !source.is_str() {
        return Err(Error::message("regex: expected a regex made by regex.new"));
    }

    regex::cached(&text_of(&source)).map_err(Error::message)
}

fn text_at(arguments: &[Value], index: usize) -> Result<String, Error> {
    regex::check_text(&bytes_of(&argument(arguments, index))).map_err(Error::message)
}

fn rewrite(arguments: &[Value], expand: bool) -> Result<Vec<Value>, Error> {
    let compiled = compiled_at(arguments)?;
    let text = text_at(arguments, 1)?;
    let replacement = text_at(arguments, 2)?;
    let rewritten =
        regex::rewritten(&compiled, &text, &replacement, expand).map_err(Error::message)?;
    Ok(vec![Value::str(&rewritten)])
}

#[expect(clippy::needless_pass_by_value)]
fn match_text(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let compiled = compiled_at(&arguments)?;
    let text = text_at(&arguments, 1)?;

    let Some(captures) = compiled.captures(&text) else {
        return Ok(vec![Value::Nil]);
    };

    let table = vm.new_table();

    for (key, found) in captures {
        let key = match key {
            CaptureKey::Name(name) => Value::str(name),
            CaptureKey::Index(index) => Value::Int(index),
        };

        table
            .borrow_mut()
            .set(key, Value::str(&found))
            .map_err(Error::message)?;
    }

    Ok(vec![Value::Table(table)])
}

#[expect(clippy::needless_pass_by_value)]
fn search(_: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let compiled = compiled_at(&arguments)?;
    let text = text_at(&arguments, 1)?;
    let offset = arguments.get(2).and_then(Value::to_integer).unwrap_or(1);
    Ok(match compiled.search(&text, offset) {
        Some((start, end)) => vec![Value::Int(start), Value::Int(end)],
        None => vec![Value::Nil],
    })
}

fn regex_library(vm: &mut Vm) -> TableRef {
    let methods = library(
        vm,
        vec![
            ("match", Value::native("match", match_text)),
            ("search", Value::native("search", search)),
            (
                "replace",
                Value::native("replace", |_, arguments| rewrite(&arguments, false)),
            ),
            (
                "substitute",
                Value::native("substitute", |_, arguments| rewrite(&arguments, true)),
            ),
        ],
    );
    let metatable = methods.clone();
    let new = Value::native("new", move |vm, arguments| {
        let source = text_of(&argument(&arguments, 0));
        regex::cached(&source).map_err(Error::message)?;
        let object = vm.new_table();
        object.borrow_mut().set_str("source", Value::str(&source));
        vm.set_metatable(&object, Some(metatable.clone()));
        Ok(vec![Value::Table(object)])
    });

    {
        let mut borrowed = methods.borrow_mut();
        borrowed.set_str("new", new);
        borrowed.set_str("__index", Value::Table(methods.clone()));
    }

    methods
}

fn preloaded(module: Value) -> Value {
    Value::native("preload", move |_, _| Ok(vec![module.clone()]))
}

#[expect(clippy::needless_pass_by_value)]
fn markdown(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let text = text_of(&argument(&arguments, 0));

    Ok(vec![from_json(
        vm,
        &astral_core::lua::host::markdown::runs(&text),
    )])
}

pub fn install(vm: &mut Vm) {
    let preload = vm.new_table();
    let json = crate::vm_json::library_value(vm);
    let base64 = base64_library(vm);
    let url = url_library(vm);

    {
        let mut borrowed = preload.borrow_mut();
        borrowed.set_str("pluto:json", preloaded(json));
        borrowed.set_str("pluto:base64", preloaded(base64));
        borrowed.set_str("pluto:url", preloaded(url));
    }

    for name in STUBBED_MODULES {
        let stub = Value::Table(vm.new_table());
        preload.borrow_mut().set_str(name, preloaded(stub));
    }

    let regex = regex_library(vm);
    vm.set_global("regex", Value::Table(regex));
    vm.set_global("native_markdown", Value::native("markdown", markdown));
    let calendar = crate::vm_hosted::calendar(vm);
    vm.set_global("calendar", calendar);

    let package = vm.new_table();
    let loaded = vm.new_table();

    {
        let mut borrowed = package.borrow_mut();
        borrowed.set_str("path", Value::str("./?.lua;./?/init.lua"));
        borrowed.set_str("loaded", Value::Table(loaded));
        borrowed.set_str("preload", Value::Table(preload));
    }

    vm.set_global("package", Value::Table(package));
}
