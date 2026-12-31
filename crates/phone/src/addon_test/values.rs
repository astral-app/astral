use astral_pluto_vm::{Kind, TableRef, Value, Vm};
use serde_json::Value as Json;

const DEEPEST: usize = 100;

pub(super) fn text_of(value: &Value) -> String {
    value
        .as_bytes()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default()
}

fn entries(table: &TableRef) -> Vec<(Value, Value)> {
    let table = table.borrow();
    let mut entries = Vec::new();
    let mut key = Value::Nil;

    while let Ok(Some((next, value))) = table.next(&key) {
        entries.push((next.clone(), value));
        key = next;
    }

    entries
}

fn table_to_json(table: &TableRef, depth: usize) -> Result<Json, String> {
    let entries = entries(table);
    let length = table.borrow().length();
    let is_list = usize::try_from(length).is_ok_and(|length| length == entries.len());

    if is_list {
        return (1..=length)
            .map(|index| to_json_at(&table.borrow().get_int(index), depth + 1))
            .collect();
    }

    entries
        .iter()
        .map(|(key, value)| Ok((text_of(key), to_json_at(value, depth + 1)?)))
        .collect()
}

fn to_json_at(value: &Value, depth: usize) -> Result<Json, String> {
    if depth > DEEPEST {
        return Err("a table contains itself".to_owned());
    }

    match value.kind() {
        Kind::Nil => Ok(Json::Null),
        Kind::Bool(flag) => Ok(flag.into()),
        Kind::Int(number) => Ok(number.into()),
        Kind::Float(number) => Ok(number.into()),
        Kind::Str(_) => Ok(text_of(value).into()),
        Kind::Table(table) => table_to_json(&table, depth),
        _ => Err(format!("a {} can't be handed over", value.type_name())),
    }
}

pub(super) fn to_json(value: &Value) -> Result<Json, String> {
    to_json_at(value, 0)
}

pub(super) fn from_json(vm: &mut Vm, value: &Json) -> Value {
    match value {
        Json::Null => Value::Nil,
        Json::Bool(flag) => Value::Bool(*flag),
        Json::Number(number) => number.as_i64().map_or_else(
            || Value::Float(number.as_f64().unwrap_or_default()),
            Value::Int,
        ),
        Json::String(text) => Value::str(text),
        Json::Array(items) => {
            let table = vm.new_table();

            for (index, item) in (1..).zip(items) {
                let item = from_json(vm, item);
                let _ = table.borrow_mut().set(Value::Int(index), item);
            }

            Value::Table(table)
        }
        Json::Object(fields) => {
            let table = vm.new_table();

            for (name, field) in fields {
                let field = from_json(vm, field);
                table.borrow_mut().set_str(name, field);
            }

            Value::Table(table)
        }
    }
}
