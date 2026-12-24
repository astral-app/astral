use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;

use crate::links::Tracked;
use crate::table::{ABSENT_NEWINDEX, Table};
use crate::value::{TableRef, Value};

const WORD: usize = size_of::<usize>();
const MAX_SCALED_OFFSET: usize = 4095 * WORD;

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub flag: usize,
    pub length: usize,
    pub pointer: usize,
    pub capacity: usize,
    pub entries_length: usize,
    pub absent: usize,
    pub meta: usize,
}

struct VecFields {
    pointer: usize,
    length: usize,
    capacity: usize,
}

fn words_of<T>(value: &T) -> &[usize] {
    unsafe {
        std::slice::from_raw_parts((value as *const T).cast::<usize>(), size_of::<T>() / WORD)
    }
}

fn only_index(words: &[usize], wanted: usize) -> Option<usize> {
    let mut found = words
        .iter()
        .enumerate()
        .filter(|(_, word)| **word == wanted);
    let (index, _) = found.next()?;
    found.next().is_none().then_some(index * WORD)
}

fn vec_fields() -> Option<VecFields> {
    let mut values: Vec<Value> = Vec::with_capacity(7);
    values.extend([Value::Nil, Value::Nil, Value::Nil]);
    let words = words_of(&values);
    Some(VecFields {
        pointer: only_index(words, values.as_ptr() as usize)?,
        length: only_index(words, 3)?,
        capacity: only_index(words, 7)?,
    })
}

fn inner_address(table: &TableRef) -> usize {
    unsafe { std::mem::transmute_copy::<TableRef, usize>(table) }
}

fn flag_offset(table: &TableRef, cell: usize) -> Option<usize> {
    let cell_words = size_of::<RefCell<Table>>() / WORD;
    let read = |offset: usize| unsafe { *((cell + offset) as *const isize) };
    let free: Vec<isize> = (0..cell_words).map(|index| read(index * WORD)).collect();
    let guard = table.borrow_mut();
    let changed: Vec<usize> = (0..cell_words)
        .filter(|index| read(index * WORD) != free[*index])
        .collect();
    let offset = match changed.as_slice() {
        [index] if read(index * WORD) < 0 && free[*index] == 0 => index * WORD,
        _ => return None,
    };
    drop(guard);
    let shared = table.borrow();
    let positive = read(offset) > 0;
    drop(shared);
    positive.then_some(offset)
}

fn probe() -> Option<Layout> {
    let vec = vec_fields()?;
    let mut table = Table::default();
    for value in 1..=3 {
        let _ = table.array_set(value, Value::Int(value));
    }
    let table: TableRef = Tracked::new(RefCell::new(table));
    let inner = inner_address(&table);
    let cell = Rc::as_ptr(&table) as usize;
    let contents = table.as_ptr() as usize;
    let flag = cell - inner + flag_offset(&table, cell)?;
    let base = contents - inner;
    let offsets = Table::OFFSETS;
    let layout = Layout {
        flag,
        length: base + offsets.array_values + vec.length,
        pointer: base + offsets.array_values + vec.pointer,
        capacity: base + offsets.array_values + vec.capacity,
        entries_length: base + offsets.entries + vec.length,
        absent: base + offsets.absent,
        meta: base + offsets.meta,
    };
    let read = |offset: usize| unsafe { *((inner + offset) as *const usize) };
    let reads_back = read(layout.length) == 3
        && read(layout.entries_length) == 0
        && read(layout.meta) == 0
        && read(layout.capacity) >= 3
        && unsafe { *(read(layout.pointer) as *const u64) } == Value::Int(1).bits();
    let scaled = [
        layout.flag,
        layout.length,
        layout.pointer,
        layout.capacity,
        layout.entries_length,
        layout.meta,
    ]
    .iter()
    .all(|offset| offset % WORD == 0 && *offset <= MAX_SCALED_OFFSET);
    let absent_fits = layout.absent <= 4095 && size_of::<Option<TableRef>>() == WORD;
    let newindex_is_bit_one = ABSENT_NEWINDEX == 2;
    (reads_back && scaled && absent_fits && newindex_is_bit_one).then_some(layout)
}

pub(super) fn table_layout() -> Option<Layout> {
    static LAYOUT: OnceLock<Option<Layout>> = OnceLock::new();
    *LAYOUT.get_or_init(probe)
}
