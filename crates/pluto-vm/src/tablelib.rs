use crate::base::{argument, bad_argument, check_integer, check_table, expected, optional_integer};
use crate::table::Table;
use crate::text::Str;
use crate::value::Kind;
use crate::value::Value;
use crate::vm::{Error, Vm};

pub(crate) fn length_of(vm: &mut Vm, list: &Value) -> Result<i64, Error> {
    match vm.length(list)?.kind() {
        Kind::Int(length) => Ok(length),
        _ => Err(Error::message("object length is not an integer")),
    }
}

pub(crate) fn get(vm: &mut Vm, list: &Value, index: i64) -> Result<Value, Error> {
    match list.kind() {
        Kind::Table(table) if table.borrow().meta.is_none() => Ok(table.borrow().get_int(index)),
        _ => vm.index(list, &Value::Int(index)),
    }
}

pub(crate) fn set(vm: &mut Vm, list: &Value, index: i64, value: Value) -> Result<(), Error> {
    vm.set_index(list, Value::Int(index), value)
}

const VALUES_PER_STEP: usize = 8;

/// Does `work` on a list that is stored in one piece and has no metamethods. Moving `moved` of its
/// values as one block costs less than moving each.
fn in_one_piece<T>(
    vm: &mut Vm,
    list: &Value,
    length: i64,
    moved: i64,
    work: impl FnOnce(&mut Table) -> Option<T>,
) -> Result<Option<T>, Error> {
    vm.charge(usize::try_from(moved).unwrap_or(0) / VALUES_PER_STEP)?;

    let Kind::Table(table) = list.kind() else {
        return Ok(None);
    };

    let fits = vm.is_plain(&table.borrow()) && table.borrow().length() == length;

    Ok(if fits {
        work(&mut table.borrow_mut())
    } else {
        None
    })
}

fn insert(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let list = Value::Table(check_table(&arguments, 0, "insert")?);
    let end = length_of(vm, &list)?.wrapping_add(1);

    match arguments.len() {
        2 => set(vm, &list, end, argument(&arguments, 1))?,
        3 => {
            let position = check_integer(&arguments, 1, "insert")?;

            if (position as u64).wrapping_sub(1) >= end as u64 {
                return Err(bad_argument(1, "insert", "position out of bounds"));
            }

            let value = argument(&arguments, 2);
            let place = usize::try_from(position).unwrap_or(0);

            if in_one_piece(vm, &list, end - 1, end - position, |table| {
                table.insert_into_list(place, value).ok()
            })?
            .is_some()
            {
                return Ok(Vec::new());
            }

            for index in (position + 1..=end).rev() {
                vm.charge(1)?;
                let moved = get(vm, &list, index - 1)?;
                set(vm, &list, index, moved)?;
            }

            set(vm, &list, position, argument(&arguments, 2))?;
        }
        _ => return Err(Error::message("wrong number of arguments to 'insert'")),
    }

    Ok(Vec::new())
}

fn remove(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let list = Value::Table(check_table(&arguments, 0, "remove")?);
    let size = length_of(vm, &list)?;
    let mut position = optional_integer(&arguments, 1, "remove", size)?;

    if arguments.len() > 1 && size != position && (position as u64).wrapping_sub(1) > size as u64 {
        return Err(bad_argument(1, "remove", "position out of bounds"));
    }

    if (1..=size).contains(&position) {
        let place = usize::try_from(position).unwrap_or(0);

        if let Some(removed) = in_one_piece(vm, &list, size, size - position, |table| {
            table.remove_from_list(place)
        })? {
            return Ok(vec![removed]);
        }
    }

    let removed = get(vm, &list, position)?;

    while position < size {
        vm.charge(1)?;
        let moved = get(vm, &list, position + 1)?;
        set(vm, &list, position, moved)?;
        position += 1;
    }

    if position <= size || arguments.len() > 1 {
        set(vm, &list, position, Value::Nil)?;
    }

    Ok(vec![removed])
}

fn concat(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let list = Value::Table(check_table(&arguments, 0, "concat")?);

    let separator = match arguments.get(1).filter(|value| !value.is_nil()) {
        None => Vec::new(),
        Some(value) => match value.as_bytes() {
            Some(bytes) => bytes.to_vec(),
            None => return Err(expected(&arguments, 1, "concat", "string")),
        },
    };

    let start = optional_integer(&arguments, 2, "concat", 1)?;

    let end = match arguments.get(3).filter(|value| !value.is_nil()) {
        None => length_of(vm, &list)?,
        _ => check_integer(&arguments, 3, "concat")?,
    };

    let mut joined = Vec::new();
    let mut index = start;

    while index <= end {
        let value = get(vm, &list, index)?;
        vm.charge(1)?;

        match value.as_bytes() {
            Some(bytes) => {
                vm.charge_bytes(bytes.len() + separator.len())?;
                crate::marks::add(Str::marks(&bytes));
                crate::origins::add(&bytes);
                joined.extend_from_slice(&bytes);
            }
            None => {
                return Err(Error::message(format!(
                    "invalid value ({}) at index {index} in table for 'concat'",
                    value.type_name()
                )));
            }
        }

        if index < end {
            joined.extend_from_slice(&separator);
        }

        vm.reserve(joined.len())?;

        if index == i64::MAX {
            break;
        }

        index += 1;
    }

    Ok(vec![Value::bytes(&joined)])
}

fn pack(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let count = arguments.len();
    let table = vm.fresh_table(count, 1);

    {
        let mut table = table.borrow_mut();
        table.set_list(0, arguments.into_iter());
        table.set_str("n", Value::Int(count as i64));
    }

    Ok(vec![Value::Table(table)])
}

fn sort_less(vm: &mut Vm, comparator: &Value, left: &Value, right: &Value) -> Result<bool, Error> {
    vm.charge(1)?;

    if comparator.is_nil() {
        return vm.less_than(left, right);
    }

    let results = vm.call(comparator.clone(), vec![left.clone(), right.clone()])?;
    Ok(results.first().is_some_and(Value::truthy))
}

fn merge_sort(vm: &mut Vm, items: &mut Vec<Value>, comparator: &Value) -> Result<(), Error> {
    if items.len() <= 1 {
        return Ok(());
    }

    let mut right = items.split_off(items.len() / 2);
    merge_sort(vm, items, comparator)?;
    merge_sort(vm, &mut right, comparator)?;
    let left = std::mem::take(items);
    let mut merged = Vec::with_capacity(left.len() + right.len());
    let (mut i, mut j) = (0, 0);

    while i < left.len() && j < right.len() {
        if sort_less(vm, comparator, &right[j], &left[i])? {
            merged.push(right[j].clone());
            j += 1;
        } else {
            merged.push(left[i].clone());
            i += 1;
        }
    }

    merged.extend_from_slice(&left[i..]);
    merged.extend_from_slice(&right[j..]);
    *items = merged;
    Ok(())
}

const MAX_SORTED: i64 = i32::MAX as i64;
const MAX_PREPARED: i64 = 1 << 16;

pub(crate) fn sort(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let list = Value::Table(check_table(&arguments, 0, "sort")?);
    let comparator = argument(&arguments, 1);

    if !matches!(
        comparator.kind(),
        Kind::Nil | Kind::Lua(_) | Kind::Native(_)
    ) {
        return Err(expected(&arguments, 1, "sort", "function"));
    }

    let size = length_of(vm, &list)?;

    if size >= MAX_SORTED {
        return Err(bad_argument(0, "sort", "array too big"));
    }

    let mut items = Vec::with_capacity(size.clamp(0, MAX_PREPARED) as usize);

    for index in 1..=size {
        vm.charge(1)?;
        items.push(get(vm, &list, index)?);
    }

    merge_sort(vm, &mut items, &comparator)?;

    for (offset, value) in items.into_iter().enumerate() {
        set(vm, &list, offset as i64 + 1, value)?;
    }

    Ok(vec![list])
}

fn move_elements(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let source = Value::Table(check_table(&arguments, 0, "move")?);
    let from = check_integer(&arguments, 1, "move")?;
    let end = check_integer(&arguments, 2, "move")?;
    let target_start = check_integer(&arguments, 3, "move")?;

    let destination = match arguments.get(4).map(Value::kind) {
        None | Some(Kind::Nil) => source.clone(),
        Some(Kind::Table(table)) => Value::Table(table.clone()),
        _ => return Err(expected(&arguments, 4, "move", "table")),
    };

    if end >= from {
        if from <= 0 && end >= i64::MAX + from {
            return Err(bad_argument(2, "move", "too many elements to move"));
        }

        let count = end - from;

        if target_start > i64::MAX - count {
            return Err(bad_argument(3, "move", "destination wrap around"));
        }

        let overlapping =
            target_start > from && target_start <= end && source.raw_equals(&destination);

        if overlapping {
            for offset in (0..=count).rev() {
                vm.charge(1)?;
                let value = get(vm, &source, from + offset)?;
                set(vm, &destination, target_start + offset, value)?;
            }
        } else {
            for offset in 0..=count {
                vm.charge(1)?;
                let value = get(vm, &source, from + offset)?;
                set(vm, &destination, target_start + offset, value)?;
            }
        }
    }

    Ok(vec![destination])
}

fn contains(vm: &mut Vm, arguments: Vec<Value>) -> Result<Vec<Value>, Error> {
    let table = check_table(&arguments, 0, "contains")?;
    let needle = argument(&arguments, 1);

    vm.charge(table.borrow().places())?;

    let entries: Vec<(Value, Value)> = {
        let table = table.borrow();
        let mut entries = Vec::new();
        let mut key = Value::Nil;

        while let Ok(Some((next_key, value))) = table.next(&key) {
            entries.push((next_key.clone(), value));
            key = next_key;
        }

        entries
    };

    for (key, value) in entries {
        if vm.equals(&value, &needle)? {
            return Ok(vec![key]);
        }
    }

    Ok(vec![Value::Nil])
}

pub fn install(vm: &mut Vm) {
    let library = vm.new_table();

    {
        let mut table = library.borrow_mut();
        table.set_str("insert", Value::native("insert", insert));
        table.set_str("remove", Value::native("remove", remove));
        table.set_str("concat", Value::native("concat", concat));
        table.set_str("pack", Value::native("pack", pack));
        table.set_str("unpack", vm.global("unpack"));
        table.set_str("sort", Value::native("sort", sort));
        table.set_str("move", Value::native("move", move_elements));
        table.set_str("contains", Value::native("contains", contains));

        for (name, function) in crate::tableextra::entries() {
            table.set_str(name, function);
        }
    }

    vm.set_global("table", Value::Table(library));
}
