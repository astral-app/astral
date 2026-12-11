use std::path::Path;

use toml::{Table, Value};

const POINTS: &str = "points";
const FLAGS: &str = "flags";
const OFFSETS: &str = "offsets";
const OPS_ARRIVED: &str = "ops_arrived";
const HOST_CALL: &str = "host_call";

fn read(path: &Path) -> Table {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| text.parse::<Table>().ok())
        .unwrap_or_default()
}

fn write(path: &Path, table: &Table) -> bool {
    crate::support::files::write_atomically(path, table.to_string().as_bytes())
}

fn section<'a>(table: &'a mut Table, name: &str) -> &'a mut Table {
    let entry = table
        .entry(name)
        .or_insert_with(|| Value::Table(Table::new()));

    if !entry.is_table() {
        *entry = Value::Table(Table::new());
    }

    entry.as_table_mut().expect("section is a table")
}

fn address(entry: &Value, field: &str) -> Option<u64> {
    entry
        .get(field)?
        .as_integer()
        .map(|value| value as u64)
        .filter(|value| *value != 0)
}

pub fn hook_points(path: &Path, build: &str) -> Option<(u64, u64)> {
    let table = read(path);
    let entry = table.get(POINTS)?.get(build)?;

    Some((address(entry, OPS_ARRIVED)?, address(entry, HOST_CALL)?))
}

pub fn remember_hook_points(path: &Path, build: &str, ops_arrived: u64, host_call: u64) -> bool {
    let mut table = read(path);
    let mut entry = Table::new();
    entry.insert(OPS_ARRIVED.into(), Value::Integer(ops_arrived as i64));
    entry.insert(HOST_CALL.into(), Value::Integer(host_call as i64));
    section(&mut table, POINTS).insert(build.into(), Value::Table(entry));

    write(path, &table)
}

/// Offsets a scan of the Phoenix build `build` found under `name`, if an earlier launch remembered them.
pub fn offsets(path: &Path, build: &str, name: &str) -> Option<Vec<u64>> {
    let found: Vec<u64> = read(path)
        .get(OFFSETS)?
        .get(build)?
        .get(name)?
        .as_array()?
        .iter()
        .map(|offset| offset.as_integer().map(|offset| offset as u64))
        .collect::<Option<_>>()?;

    (!found.is_empty() && !found.contains(&0)).then_some(found)
}

/// Remembers the offsets a scan of `build` found under `name`; an empty or zero result is not kept.
pub fn remember_offsets(path: &Path, build: &str, name: &str, found: &[u64]) -> bool {
    if build.is_empty() || found.is_empty() || found.contains(&0) {
        return false;
    }

    let mut table = read(path);
    let offsets = section(&mut table, OFFSETS);
    let entry = offsets
        .entry(build)
        .or_insert_with(|| Value::Table(Table::new()));

    if !entry.is_table() {
        *entry = Value::Table(Table::new());
    }

    let list = found
        .iter()
        .map(|offset| Value::Integer(*offset as i64))
        .collect();
    entry
        .as_table_mut()
        .expect("build entry is a table")
        .insert(name.into(), Value::Array(list));

    write(path, &table)
}

pub fn flag(path: &Path, key: &str) -> bool {
    read(path)
        .get(FLAGS)
        .and_then(|flags| flags.get(key))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

pub fn set_flag(path: &Path, key: &str) -> bool {
    let mut table = read(path);
    section(&mut table, FLAGS).insert(key.into(), Value::Boolean(true));

    write(path, &table)
}
