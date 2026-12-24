use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::base::{
    argument, bad_argument, check_function, check_integer, check_table, clamped_size,
    optional_integer,
};

use crate::table::Table;
use crate::tablelib::{get, length_of, set};
use crate::value::{Kind, TableRef, Value};
use crate::vm::{Error, Vm};

type Results = Result<Vec<Value>, Error>;

const CLONE_DEPTH: i64 = 100;
const COPY_STEPS: usize = 16;

fn next(table: &TableRef, key: &Value) -> Result<Option<(Value, Value)>, Error> {
    table.borrow().next(key).map_err(Error::message)
}

/// Visits every pair as it stands, so the visitor may change the pair it is shown.
fn visit(
    vm: &mut Vm,
    table: &TableRef,
    mut visitor: impl FnMut(&mut Vm, Value, Value) -> Result<bool, Error>,
) -> Result<(), Error> {
    let mut key = Value::Nil;

    while let Some((next_key, value)) = next(table, &key)? {
        key = next_key.clone();

        vm.charge(1)?;

        if !visitor(vm, next_key, value)? {
            break;
        }
    }

    Ok(())
}

fn copy(vm: &mut Vm, table: &TableRef) -> Result<TableRef, Error> {
    let (bytes, places) = (table.borrow().bytes(), table.borrow().places());
    vm.charge(COPY_STEPS + places)?;
    vm.reserve(bytes)?;
    let copy = table.borrow().duplicate();
    Ok(vm.hold_table(copy))
}

fn target(
    vm: &mut Vm,
    arguments: &[Value],
    name: &str,
    copied: bool,
) -> Result<(TableRef, Value), Error> {
    let table = check_table(arguments, 0, name)?;
    let table = if copied { copy(vm, &table)? } else { table };
    Ok((table.clone(), Value::Table(table)))
}

fn call_one(vm: &mut Vm, function: &Value, arguments: Vec<Value>) -> Result<Value, Error> {
    Ok(vm
        .call(function.clone(), arguments)?
        .into_iter()
        .next()
        .unwrap_or_default())
}

fn call_with(vm: &mut Vm, arguments: &[Value], key: &Value, value: &Value) -> Result<Value, Error> {
    let passed = if argument(arguments, 2).truthy() {
        vec![key.clone(), value.clone()]
    } else {
        vec![value.clone()]
    };

    call_one(vm, &argument(arguments, 1), passed)
}

fn foreach(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let table = check_table(&arguments, 0, "foreach")?;
    check_function(&arguments, 1, "foreach")?;
    let mut found = Vec::new();

    visit(vm, &table, |vm, key, value| {
        let result = call_with(vm, &arguments, &key, &value)?;

        if result.is_nil() {
            return Ok(true);
        }

        found.push(result);
        Ok(false)
    })?;

    Ok(found)
}

fn filter(name: &'static str, copied: bool) -> Value {
    Value::native(name, move |vm, arguments| {
        check_table(&arguments, 0, name)?;
        check_function(&arguments, 1, name)?;
        let (table, result) = target(vm, &arguments, name, copied)?;
        visit(vm, &table, |vm, key, value| {
            if !call_with(vm, &arguments, &key, &value)?.truthy() {
                vm.set_index(&result, key, Value::Nil)?;
            }

            Ok(true)
        })?;
        Ok(vec![result])
    })
}

fn map(name: &'static str, copied: bool) -> Value {
    Value::native(name, move |vm, arguments| {
        check_table(&arguments, 0, name)?;
        check_function(&arguments, 1, name)?;
        let (table, result) = target(vm, &arguments, name, copied)?;
        visit(vm, &table, |vm, key, value| {
            let mapped = call_with(vm, &arguments, &key, &value)?;
            vm.set_index(&result, key, mapped)?;
            Ok(true)
        })?;
        Ok(vec![result])
    })
}

fn reverse(name: &'static str, copied: bool) -> Value {
    Value::native(name, move |vm, arguments| {
        let source = check_table(&arguments, 0, name)?;
        let length = source.borrow().length();
        vm.charge(clamped_size(length))?;

        let result = if copied {
            vm.fresh_table(0, 0)
        } else {
            source.clone()
        };

        let values: Vec<Value> = (1..=length)
            .rev()
            .map(|index| source.borrow().get_int(index))
            .collect();

        result.borrow_mut().set_list(0, values.into_iter());
        Ok(vec![Value::Table(result)])
    })
}

/// Closes the gaps between whole-number keys, keeping their order.
fn reorder(name: &'static str, copied: bool) -> Value {
    Value::native(name, move |vm, arguments| {
        let source = check_table(&arguments, 0, name)?;
        let mut numbered = Vec::new();
        visit(vm, &source, |_, key, value| {
            if let Some(index) = key.int() {
                numbered.push((index, value));
            }

            Ok(true)
        })?;
        numbered.sort_by_key(|(index, _)| *index);
        let result = Value::Table(if copied { vm.fresh_table(0, 0) } else { source });

        if !copied {
            for (index, _) in &numbered {
                vm.set_index(&result, Value::Int(*index), Value::Nil)?;
            }
        }

        for (index, (_, value)) in (1..).zip(numbered) {
            set(vm, &result, index, value)?;
        }

        Ok(vec![result])
    })
}

fn size(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let table = check_table(&arguments, 0, "size")?;
    vm.charge(table.borrow().places())?;
    let table = table.borrow();
    let mut count = 0;
    table.visit_slots(|_, value| count += i64::from(!value.is_nil()));

    if argument(&arguments, 1).truthy() {
        count -= (1..=table.array_len() as i64)
            .filter(|index| !table.get_int(*index).is_nil())
            .count() as i64;
    }

    Ok(vec![Value::Int(count)])
}

fn reduce(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let table = check_table(&arguments, 0, "reduce")?;
    let function = check_function(&arguments, 1, "reduce")?;

    let mut total = match argument(&arguments, 2) {
        start if start.is_nil() => Value::Int(0),
        start => start,
    };

    visit(vm, &table, |vm, _, value| {
        total = call_one(vm, &function, vec![total.clone(), value])?;
        Ok(true)
    })?;

    Ok(vec![total])
}

fn find(name: &'static str, gives_key: bool) -> Value {
    Value::native(name, move |vm, arguments| {
        let table = check_table(&arguments, 0, name)?;
        let function = check_function(&arguments, 1, name)?;
        let mut found = Value::Nil;

        visit(vm, &table, |vm, key, value| {
            if !call_one(vm, &function, vec![value.clone()])?.truthy() {
                return Ok(true);
            }

            found = if gives_key { key } else { value };
            Ok(false)
        })?;

        Ok(vec![found])
    })
}

fn checkall(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let table = check_table(&arguments, 0, "checkall")?;
    let function = check_function(&arguments, 1, "checkall")?;
    let mut verdict = Value::Bool(true);

    visit(vm, &table, |vm, _, value| {
        let result = call_one(vm, &function, vec![value])?;
        let passes = result.truthy();

        if !passes {
            verdict = result;
        }

        Ok(passes)
    })?;

    Ok(vec![verdict])
}

fn clear(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let table = check_table(&arguments, 0, "clear")?;
    let mut keys = Vec::new();
    visit(vm, &table, |_, key, _| {
        keys.push(key);
        Ok(true)
    })?;
    let mut table = table.borrow_mut();

    for key in keys.into_iter().rev() {
        table.set(key, Value::Nil).map_err(Error::message)?;
    }

    Ok(Vec::new())
}

fn getn(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let list = Value::Table(check_table(&arguments, 0, "getn")?);
    Ok(vec![Value::Int(length_of(vm, &list)?)])
}

fn back(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let list = Value::Table(check_table(&arguments, 0, "back")?);
    let last = length_of(vm, &list)?;
    Ok(vec![get(vm, &list, last)?])
}

fn wrapped_index(vm: &mut Vm, arguments: &[Value], name: &str) -> Result<(Value, i64), Error> {
    let list = Value::Table(check_table(arguments, 0, name)?);
    let before = check_integer(arguments, 1, name)?.wrapping_sub(1);
    let length = length_of(vm, &list)?;
    let index = before.checked_rem(length).unwrap_or(before).wrapping_add(1);
    Ok((list, index))
}

fn modget(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let (list, index) = wrapped_index(vm, &arguments, "modget")?;
    Ok(vec![get(vm, &list, index)?])
}

fn modset(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let (list, index) = wrapped_index(vm, &arguments, "modset")?;
    set(vm, &list, index, argument(&arguments, 2))?;
    Ok(Vec::new())
}

fn list_of(vm: &mut Vm, values: Vec<Value>) -> Results {
    vm.charge(values.len())?;
    vm.reserve(values.len() * size_of::<Value>())?;
    let list = vm.fresh_table(values.len(), 0);

    for (index, value) in (1..).zip(values) {
        list.borrow_mut()
            .set(Value::Int(index), value)
            .map_err(Error::message)?;
    }

    Ok(vec![Value::Table(list)])
}

fn keys(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let mut keys = Vec::new();
    visit(vm, &check_table(&arguments, 0, "keys")?, |_, key, _| {
        keys.push(key);
        Ok(true)
    })?;
    list_of(vm, keys)
}

fn values(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let mut values = Vec::new();
    visit(vm, &check_table(&arguments, 0, "values")?, |_, _, value| {
        values.push(value);
        Ok(true)
    })?;
    list_of(vm, values)
}

fn countvalues(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let table = check_table(&arguments, 0, "countvalues")?;
    let counts = vm.fresh_table(0, 0);

    visit(vm, &table, |_, _, value| {
        let count = counts.borrow().get(&value).int().unwrap_or(0);
        counts
            .borrow_mut()
            .set(value, Value::Int(count + 1))
            .map_err(Error::message)?;
        Ok(true)
    })?;

    Ok(vec![Value::Table(counts)])
}

fn is_new(seen: &RefCell<Table>, value: &Value) -> Result<bool, Error> {
    if !seen.borrow().get(value).is_nil() {
        return Ok(false);
    }

    seen.borrow_mut()
        .set(value.clone(), Value::Bool(true))
        .map_err(Error::message)?;
    Ok(true)
}

fn deduplicate(name: &'static str) -> Value {
    Value::native(name, move |vm, arguments| {
        let table = check_table(&arguments, 0, name)?;
        let result = Value::Table(table.clone());
        let seen = vm.new_table();

        visit(vm, &table, |vm, key, value| {
            if !is_new(&seen, &value)? {
                vm.set_index(&result, key, Value::Nil)?;
            }

            Ok(true)
        })?;

        Ok(vec![result])
    })
}

fn deduplicated(name: &'static str) -> Value {
    Value::native(name, move |vm, arguments| {
        let table = check_table(&arguments, 0, name)?;
        let seen = vm.new_table();
        let mut kept = Vec::new();

        visit(vm, &table, |_, _, value| {
            if is_new(&seen, &value)? {
                kept.push(value);
            }

            Ok(true)
        })?;

        list_of(vm, kept)
    })
}

fn slice(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let list = Value::Table(check_table(&arguments, 0, "slice")?);
    let length = length_of(vm, &list)?;

    let from_end = |index: i64| {
        if index < 0 {
            length.saturating_add(index).saturating_add(1)
        } else {
            index
        }
    };

    let start = from_end(check_integer(&arguments, 1, "slice")?);
    let end = from_end(optional_integer(&arguments, 2, "slice", length)?).min(length);
    let mut kept = Vec::new();

    for index in start.max(-length)..=end {
        vm.charge(1)?;
        let value = get(vm, &list, index)?;

        if !value.is_nil() {
            kept.push(value);
        }
    }

    list_of(vm, kept)
}

fn chunk(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let table = check_table(&arguments, 0, "chunk")?;
    let size = check_integer(&arguments, 1, "chunk")?;
    let length = usize::try_from(size)
        .ok()
        .filter(|size| *size > 0)
        .ok_or_else(|| {
            Error::message(format!(
                "argument 'size' to table.chunk must be greater than zero (got {size})"
            ))
        })?;
    let mut values = Vec::new();
    visit(vm, &table, |_, _, value| {
        values.push(value);
        Ok(true)
    })?;
    let mut chunks = Vec::new();

    for part in values.chunks(length) {
        chunks.extend(list_of(vm, part.to_vec())?);
    }

    list_of(vm, chunks)
}

fn invert(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let table = check_table(&arguments, 0, "invert")?;
    let inverted = vm.fresh_table(0, 0);

    visit(vm, &table, |_, key, value| {
        inverted
            .borrow_mut()
            .set(value, key)
            .map_err(Error::message)?;
        Ok(true)
    })?;

    Ok(vec![Value::Table(inverted)])
}

fn isarray(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let table = check_table(&arguments, 0, "isarray")?;
    let (mut count, mut highest, mut numbered) = (0, 0, true);

    visit(vm, &table, |_, key, _| {
        numbered = key.int().is_some_and(|index| {
            count += 1;
            highest = highest.max(index);
            index > 0
        });
        Ok(numbered)
    })?;

    Ok(vec![Value::Bool(numbered && count == highest)])
}

fn create(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let mut sizes = [0; 2];

    for (index, size) in sizes.iter_mut().enumerate() {
        let wanted = if index == 0 {
            check_integer(&arguments, 0, "create")?
        } else {
            optional_integer(&arguments, index, "create", 0)?
        };

        *size = i32::try_from(wanted)
            .ok()
            .and_then(|wanted| usize::try_from(wanted).ok())
            .ok_or_else(|| bad_argument(index, "create", "out of range"))?;
    }

    let [array, hash] = sizes.map(|size| size.min(1 << 16));
    Ok(vec![Value::Table(vm.fresh_table(array, hash))])
}

/// Copies the tables inside too, `depth` levels down. A table that shows up twice is copied once,
/// so the copy has the same shape, loops included.
fn clone_table(vm: &mut Vm, table: &TableRef, depth: i64) -> Result<TableRef, Error> {
    let first = copy(vm, table)?;
    let mut copies = HashMap::from([(Rc::as_ptr(table), first.clone())]);
    let mut level = vec![(table.clone(), first.clone())];

    for _ in 1..depth {
        let mut below = Vec::new();

        for (source, clone) in level {
            visit(vm, &source, |vm, key, value| {
                let Kind::Table(inner) = value.kind() else {
                    return Ok(true);
                };

                let copied = match copies.get(&Rc::as_ptr(&inner)) {
                    Some(copied) => copied.clone(),
                    None => {
                        let copied = copy(vm, &inner)?;
                        copies.insert(Rc::as_ptr(&inner), copied.clone());
                        below.push((inner.clone(), copied.clone()));
                        copied
                    }
                };

                clone
                    .borrow_mut()
                    .set(key, Value::Table(copied))
                    .map_err(Error::message)?;
                Ok(true)
            })?;
        }

        if below.is_empty() {
            break;
        }

        level = below;
    }

    Ok(first)
}

fn clone(vm: &mut Vm, arguments: Vec<Value>) -> Results {
    let table = check_table(&arguments, 0, "clone")?;
    let depth = optional_integer(&arguments, 1, "clone", CLONE_DEPTH)?;

    if depth < 1 {
        return Err(bad_argument(1, "clone", "depth must be at least 1"));
    }

    Ok(vec![Value::Table(clone_table(
        vm,
        &table,
        depth.min(CLONE_DEPTH),
    )?)])
}

fn sorted(vm: &mut Vm, mut arguments: Vec<Value>) -> Results {
    let table = copy(vm, &check_table(&arguments, 0, "sorted")?)?;
    arguments[0] = Value::Table(table);
    crate::tablelib::sort(vm, arguments)
}

fn extreme(name: &'static str, start: i64) -> Value {
    Value::native(name, move |vm, arguments| {
        let pick = vm.index(&vm.global("math"), &Value::str(name))?;
        reduce(vm, vec![argument(&arguments, 0), pick, Value::Int(start)])
    })
}

pub fn entries() -> Vec<(&'static str, Value)> {
    vec![
        ("foreach", Value::native("foreach", foreach)),
        ("filter", filter("filter", false)),
        ("filtered", filter("filtered", true)),
        ("map", map("map", false)),
        ("mapped", map("mapped", true)),
        ("reverse", reverse("reverse", false)),
        ("reversed", reverse("reversed", true)),
        ("reorder", reorder("reorder", false)),
        ("reordered", reorder("reordered", true)),
        ("size", Value::native("size", size)),
        ("reduce", Value::native("reduce", reduce)),
        ("find", find("find", false)),
        ("findindex", find("findindex", true)),
        ("findkey", find("findkey", true)),
        ("checkall", Value::native("checkall", checkall)),
        ("clear", Value::native("clear", clear)),
        ("getn", Value::native("getn", getn)),
        ("back", Value::native("back", back)),
        ("modget", Value::native("modget", modget)),
        ("modset", Value::native("modset", modset)),
        ("keys", Value::native("keys", keys)),
        ("values", Value::native("values", values)),
        ("countvalues", Value::native("countvalues", countvalues)),
        ("dedup", deduplicate("dedup")),
        ("deduplicate", deduplicate("deduplicate")),
        ("deduped", deduplicated("deduped")),
        ("deduplicated", deduplicated("deduplicated")),
        ("slice", Value::native("slice", slice)),
        ("chunk", Value::native("chunk", chunk)),
        ("invert", Value::native("invert", invert)),
        ("isarray", Value::native("isarray", isarray)),
        ("create", Value::native("create", create)),
        ("clone", Value::native("clone", clone)),
        ("sorted", Value::native("sorted", sorted)),
        ("min", extreme("min", i64::MAX)),
        ("max", extreme("max", i64::MIN)),
    ]
}
