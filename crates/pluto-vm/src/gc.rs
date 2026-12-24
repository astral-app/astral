use crate::value::Kind;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};
use std::rc::Rc;

use crate::links::{Links, Tracked};
use crate::memory::Account;
use crate::table::Table;
use crate::text::Str;
use crate::value::{CellRef, Closure, Graveyard, Native, TableRef, Upvalue, Userdata, Value};
use crate::vm::{Coroutine, Vm};

const FIRST_THRESHOLD: usize = 4096;
const GROWTH: usize = 2;
const RECOUNT_SHARE: usize = 2;
const ADDRESS_MULTIPLIER: u64 = 0x9E37_79B9_7F4A_7C15;

/// Addresses are already distinct, so one multiplication spreads them well enough.
#[derive(Clone, Copy, Default)]
struct AddressHasher(u64);

impl Hasher for AddressHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_usize(usize::from(*byte));
        }
    }

    fn write_usize(&mut self, address: usize) {
        self.0 = (self.0 ^ address as u64)
            .wrapping_mul(ADDRESS_MULTIPLIER)
            .rotate_right(u32::BITS);
    }
}

type AddressSet = HashSet<usize, BuildHasherDefault<AddressHasher>>;
type AddressMap = HashMap<usize, usize, BuildHasherDefault<AddressHasher>>;

fn table_address(table: &TableRef) -> usize {
    Rc::as_ptr(table) as *const u8 as usize
}

#[derive(Default)]
pub(crate) struct Heap {
    tables: Links<Tracked<RefCell<Table>>>,
    closures: Links<Closure>,
    cells: Links<Tracked<RefCell<Upvalue>>>,
    finalizable: Vec<TableRef>,
    known_finalizable: AddressSet,
    allocated: usize,
    live: usize,
    threshold: usize,
    pub(crate) due: bool,
    pub(crate) account: Account,
    graveyard: Graveyard,
}

impl Heap {
    pub(crate) fn allocated(&mut self) {
        self.allocated += 1;

        if self.allocated >= FIRST_THRESHOLD.max(self.live / RECOUNT_SHARE)
            || self.account.is_over()
        {
            self.due = true;
        }
    }

    fn counted(&mut self, live: usize) {
        self.due = false;
        self.allocated = 0;
        self.live = live;
    }

    /// Counts the living objects. Returns whether there are so many that looking for unreachable
    /// cycles is worth it.
    fn recount(&mut self, threads: usize) -> bool {
        self.counted(self.tables.count() + self.closures.count() + self.cells.count() + threads);

        self.live >= self.threshold.max(FIRST_THRESHOLD) || self.account.is_over()
    }

    pub(crate) fn track_table(&mut self, table: &TableRef) {
        self.tables.push(table);
        self.allocated();
    }

    pub(crate) fn track_closure(&mut self, closure: &Rc<Closure>) {
        self.closures.push(closure);
        self.allocated();
    }

    pub(crate) fn track_cell(&mut self, cell: &CellRef) {
        self.cells.push(cell);
        self.allocated();
    }

    pub(crate) fn finalize_later(&mut self, table: &TableRef) {
        if self.known_finalizable.insert(table_address(table)) {
            self.finalizable.push(table.clone());
        }
    }

    pub(crate) fn live_closures(&self) -> Vec<Rc<Closure>> {
        self.closures.objects().collect()
    }

    pub(crate) fn new_objects(&self) -> usize {
        self.allocated
    }
}

#[derive(Clone)]
enum Object {
    Table(TableRef),
    Closure(Rc<Closure>),
    Cell(CellRef),
    Thread(Rc<RefCell<Coroutine>>),
    Native(Rc<Native>),
}

impl Object {
    fn address(&self) -> usize {
        match self {
            Object::Table(table) => Rc::as_ptr(table) as *const u8 as usize,
            Object::Closure(closure) => Rc::as_ptr(closure) as *const u8 as usize,
            Object::Cell(cell) => Rc::as_ptr(cell) as *const u8 as usize,
            Object::Thread(thread) => Rc::as_ptr(thread) as *const u8 as usize,
            Object::Native(native) => Rc::as_ptr(native) as *const u8 as usize,
        }
    }

    fn bytes(&self) -> usize {
        match self {
            Object::Table(table) => {
                let Ok(table) = table.try_borrow() else {
                    return 0;
                };

                table_bytes(&table)
            }
            Object::Closure(closure) => {
                size_of::<Closure>() + closure.upvalues.len() * size_of::<usize>()
            }
            Object::Cell(cell) => match cell.try_borrow().as_deref() {
                Ok(Upvalue::Closed(value)) => size_of::<Upvalue>() + value_bytes(value),
                _ => size_of::<Upvalue>(),
            },
            Object::Thread(thread) => {
                let mut bytes = size_of::<Coroutine>();

                if let Ok(thread) = thread.try_borrow() {
                    thread.visit_references(
                        &mut |value| bytes += value_bytes(value),
                        &mut |_| (),
                        &mut |_| (),
                    );
                }

                bytes
            }
            Object::Native(native) => {
                size_of::<Native>() + native.held().iter().map(value_bytes).sum::<usize>()
            }
        }
    }

    fn strong(&self) -> usize {
        match self {
            Object::Table(table) => Rc::strong_count(table),
            Object::Closure(closure) => Rc::strong_count(closure),
            Object::Cell(cell) => Rc::strong_count(cell),
            Object::Thread(thread) => Rc::strong_count(thread),
            Object::Native(native) => Rc::strong_count(native),
        }
    }
}

pub(crate) fn table_bytes(table: &Table) -> usize {
    let mut bytes = table.bytes();
    table.visit_slots(|key, value| {
        bytes += value_bytes(key) + value_bytes(value) - 2 * size_of::<Value>();
    });

    bytes
}

/// Splits the size of a shared string or userdata between everything that points to it.
fn value_bytes(value: &Value) -> usize {
    size_of::<Value>()
        + match value.kind() {
            Kind::Str(text) => text.len() / Str::strong_count(&text),
            Kind::Userdata(userdata) => userdata.size() / Rc::strong_count(&userdata),
            _ => 0,
        }
}

fn value_address(value: &Value) -> Option<usize> {
    match value.kind() {
        Kind::Table(table) => Some(Rc::as_ptr(&table) as *const u8 as usize),
        Kind::Lua(closure) => Some(Rc::as_ptr(&closure) as *const u8 as usize),
        Kind::Thread(thread) => Some(Rc::as_ptr(&thread) as *const u8 as usize),
        Kind::Native(native) if !native.held().is_empty() => {
            Some(Rc::as_ptr(&native) as *const u8 as usize)
        }
        _ => None,
    }
}

#[derive(Clone, Copy, Default)]
struct Weakness {
    keys: bool,
    values: bool,
}

fn weakness(table: &Table) -> Weakness {
    let Some(meta) = &table.meta else {
        return Weakness::default();
    };

    let Ok(meta) = meta.try_borrow() else {
        return Weakness::default();
    };

    let mode = meta.get_str("__mode");

    let Kind::Str(mode) = mode.kind() else {
        return Weakness::default();
    };

    Weakness {
        keys: mode.contains(&b'k'),
        values: mode.contains(&b'v'),
    }
}

struct WeakKey {
    owner: usize,
    key: usize,
    value: Option<usize>,
}

/// Every reference between tracked objects, as positions in `objects`.
struct Graph {
    objects: Vec<Object>,
    index: AddressMap,
    strong: Vec<usize>,
    strong_ends: Vec<usize>,
    weak_values: Vec<(usize, usize)>,
    weak_keys: Vec<WeakKey>,
    open_cells: Vec<(usize, usize)>,
}

impl Graph {
    fn target(&self, address: usize) -> Option<usize> {
        self.index.get(&address).copied()
    }

    fn strong_of(&self, position: usize) -> &[usize] {
        let start = if position == 0 {
            0
        } else {
            self.strong_ends[position - 1]
        };

        &self.strong[start..self.strong_ends[position]]
    }

    fn add_strong(&mut self, address: usize) {
        self.strong.extend(self.target(address));
    }

    /// The position of what a value points to. A native function that holds values has no list of
    /// its own to be found in, so it joins the objects here.
    fn position(&mut self, value: &Value) -> Option<usize> {
        let address = value_address(value)?;

        if let Kind::Native(native) = value.kind()
            && !self.index.contains_key(&address)
        {
            self.index.insert(address, self.objects.len());
            self.objects.push(Object::Native((*native).clone()));
        }

        self.target(address)
    }

    fn add_value(&mut self, value: &Value) {
        let target = self.position(value);
        self.strong.extend(target);
    }

    fn add_weak_value(&mut self, owner: usize, value: &Value) {
        let target = self.position(value);
        self.weak_values
            .extend(target.map(|target| (owner, target)));
    }

    fn add_table(&mut self, owner: usize, table: &Table) {
        let mode = weakness(table);

        if let Some(meta) = &table.meta {
            self.add_strong(Rc::as_ptr(meta) as *const u8 as usize);
        }

        table.visit_slots(|key, value| match (mode.keys, mode.values) {
            (false, false) => {
                self.add_value(key);
                self.add_value(value);
            }
            (false, true) => {
                self.add_value(key);
                self.add_weak_value(owner, value);
            }
            (true, true) => {
                self.add_weak_value(owner, key);
                self.add_weak_value(owner, value);
            }
            (true, false) => match self.position(key) {
                Some(key) => {
                    let value = self.position(value);
                    self.weak_keys.push(WeakKey { owner, key, value });
                }
                None => self.add_value(value),
            },
        });
    }

    fn add_object(&mut self, position: usize) -> Option<()> {
        match self.objects[position].clone() {
            Object::Table(table) => self.add_table(position, &*table.try_borrow().ok()?),
            Object::Closure(closure) => {
                for cell in &closure.upvalues {
                    self.add_strong(Rc::as_ptr(cell) as *const u8 as usize);
                }
            }
            Object::Cell(cell) => {
                if let Upvalue::Closed(value) = &*cell.try_borrow().ok()? {
                    self.add_value(value);
                }
            }
            Object::Thread(thread) => {
                let thread = thread.try_borrow().ok()?;
                let found = RefCell::new(Vec::new());
                let mut natives = Vec::new();
                thread.visit_references(
                    &mut |value| match value.kind() {
                        Kind::Native(_) => natives.push(value.clone()),
                        _ => found.borrow_mut().extend(value_address(value)),
                    },
                    &mut |closure| {
                        found
                            .borrow_mut()
                            .push(Rc::as_ptr(closure) as *const u8 as usize);
                    },
                    &mut |cell| {
                        found
                            .borrow_mut()
                            .push(Rc::as_ptr(cell) as *const u8 as usize);
                    },
                );

                for address in found.into_inner() {
                    self.add_strong(address);
                }

                for native in &natives {
                    self.add_value(native);
                }
            }
            Object::Native(native) => {
                for value in native.held() {
                    self.add_value(value);
                }
            }
        }

        self.strong_ends.push(self.strong.len());
        Some(())
    }
}

/// The coroutine an open variable still lives in, by its position.
fn open_thread(object: &Object, threads: &HashMap<usize, usize>) -> Option<usize> {
    let Object::Cell(cell) = object else {
        return None;
    };

    match &*cell.try_borrow().ok()? {
        Upvalue::Open(thread, _) => threads.get(thread).copied(),
        Upvalue::Closed(_) => None,
    }
}

impl Vm {
    pub fn set_userdata_metatable(&mut self, userdata: &Userdata, meta: Option<TableRef>) {
        let finalized = meta
            .as_ref()
            .is_some_and(|meta| !meta.borrow().get_str("__gc").is_nil());
        *userdata.meta.borrow_mut() = meta;
        userdata.finalize_into(finalized.then(|| self.heap.graveyard.clone()));
    }

    /// Calls `__gc` for userdata that nothing points to any more.
    #[inline(always)]
    pub fn finalize_userdata(&mut self) {
        if !self.heap.graveyard.borrow().is_empty() {
            self.empty_graveyard();
        }
    }

    #[cold]
    fn empty_graveyard(&mut self) {
        let buried = std::mem::take(&mut *self.heap.graveyard.borrow_mut());

        for value in buried {
            self.finalize(value);
        }
    }

    fn finalize(&mut self, value: Value) {
        let handler = self
            .metatable(&value)
            .map(|meta| meta.borrow().get_str("__gc"))
            .unwrap_or_default();

        if matches!(handler.kind(), Kind::Lua(_) | Kind::Native(_)) {
            let _ = self.call(handler, vec![value]);
        }
    }

    fn heap_graph(&mut self) -> Option<Graph> {
        let mut objects = Vec::with_capacity(self.heap.live);
        objects.extend(self.heap.tables.objects().map(Object::Table));
        objects.extend(self.heap.closures.objects().map(Object::Closure));
        objects.extend(self.heap.cells.objects().map(Object::Cell));
        let mut threads = HashMap::new();
        self.threads.prune();

        for (id, thread) in self.threads.coroutines() {
            threads.insert(id, objects.len());
            objects.push(Object::Thread(thread));
        }

        self.heap.counted(objects.len());

        let index = objects
            .iter()
            .enumerate()
            .map(|(position, object)| (object.address(), position))
            .collect();
        let count = objects.len();

        let mut graph = Graph {
            objects,
            index,
            strong: Vec::with_capacity(count),
            strong_ends: Vec::with_capacity(count),
            weak_values: Vec::new(),
            weak_keys: Vec::new(),
            open_cells: Vec::new(),
        };

        let mut position = 0;

        while position < graph.objects.len() {
            graph.add_object(position)?;
            position += 1;
        }

        graph.open_cells = graph
            .objects
            .iter()
            .enumerate()
            .filter_map(|(position, object)| Some((position, open_thread(object, &threads)?)))
            .collect();

        Some(graph)
    }

    pub fn collect_garbage(&mut self) -> usize {
        self.clear_dead_stack(true);
        self.collect()
    }

    fn recount(&mut self) -> bool {
        self.threads.prune();
        self.heap.recount(self.threads.count())
    }

    pub(crate) fn collect_at_allocation(&mut self) -> usize {
        if !self.recount() {
            return 0;
        }

        self.clear_dead_stack(false);
        let cleared = self.collect();

        if self.heap.account.is_over() {
            self.fuel = 0;
        }

        cleared
    }

    /// Collects at any point, so everything up to the top of the stack counts as used.
    pub(crate) fn collect_under_pressure(&mut self) {
        self.collect();
    }

    pub(crate) fn collect_when_due(&mut self) {
        if self.heap.due && self.recount() {
            self.collect();
        }
    }

    fn collect(&mut self) -> usize {
        let Some(graph) = self.heap_graph() else {
            return 0;
        };

        let Some(mut marked) = self.reachable(&graph) else {
            return 0;
        };

        let mut finalize = Vec::new();
        self.heap.finalizable.retain(|table| {
            let address = table_address(table);
            let unreachable = graph
                .target(address)
                .is_some_and(|position| !marked[position]);

            if unreachable {
                self.heap.known_finalizable.remove(&address);
                finalize.push(table.clone());
            }

            !unreachable
        });
        let resurrected: Vec<usize> = finalize
            .iter()
            .filter_map(|table| graph.target(Rc::as_ptr(table) as *const u8 as usize))
            .collect();
        mark_resurrected(&graph, &mut marked, resurrected);

        clear_weak_entries(&graph, &marked);
        let cleared = clear_garbage(&graph, &marked);
        let live = marked.iter().filter(|flag| **flag).count();
        let held = graph
            .objects
            .iter()
            .zip(&marked)
            .filter(|(_, marked)| **marked)
            .map(|(object, _)| object.bytes())
            .sum::<usize>();
        drop(graph);
        let stacked: usize = self.stack.iter().map(value_bytes).sum();
        self.heap.account.measured(held + stacked);
        self.heap.threshold = live.saturating_mul(GROWTH);

        for table in finalize {
            self.finalize(Value::Table(table));
        }

        self.finalize_userdata();
        cleared
    }

    fn reachable(&self, graph: &Graph) -> Option<Vec<bool>> {
        let mut references: Vec<i64> = graph
            .objects
            .iter()
            .map(|object| object.strong() as i64 - 1)
            .collect();

        for table in &self.heap.finalizable {
            if let Some(position) = graph.target(Rc::as_ptr(table) as *const u8 as usize) {
                references[position] -= 1;
            }
        }

        for target in &graph.strong {
            references[*target] -= 1;
        }

        for (_, target) in &graph.weak_values {
            references[*target] -= 1;
        }

        for weak in &graph.weak_keys {
            references[weak.key] -= 1;

            if let Some(value) = weak.value {
                references[value] -= 1;
            }
        }

        if references.iter().any(|count| *count < 0) {
            return None;
        }

        let mut marked = vec![false; graph.objects.len()];
        let roots = (0..graph.objects.len())
            .filter(|position| references[*position] > 0)
            .collect();
        mark_from(graph, &mut marked, roots, |_| false);
        Some(marked)
    }
}

/// Keeps finalized tables and everything they lead to, weak references included.
fn mark_resurrected(graph: &Graph, marked: &mut [bool], roots: Vec<usize>) {
    if !roots.is_empty() {
        let reached = marked.to_vec();
        mark_from(graph, marked, roots, |owner| !reached[owner]);
    }
}

fn mark_from(
    graph: &Graph,
    marked: &mut [bool],
    roots: Vec<usize>,
    through_weak: impl Fn(usize) -> bool,
) {
    let mut queue = roots;

    loop {
        while let Some(position) = queue.pop() {
            if std::mem::replace(&mut marked[position], true) {
                continue;
            }

            queue.extend(
                graph
                    .strong_of(position)
                    .iter()
                    .copied()
                    .filter(|target| !marked[*target]),
            );
        }

        let mut follow = |owner: usize, target: usize| {
            if marked[owner] && !marked[target] {
                queue.push(target);
            }
        };

        for (cell, thread) in &graph.open_cells {
            follow(*cell, *thread);
        }

        for (owner, target) in &graph.weak_values {
            if through_weak(*owner) {
                follow(*owner, *target);
            }
        }

        for weak in &graph.weak_keys {
            let through = through_weak(weak.owner);

            if through {
                follow(weak.owner, weak.key);
            }

            if let Some(value) = weak.value
                && (through || marked[weak.key])
            {
                follow(weak.owner, value);
            }
        }

        if queue.is_empty() {
            return;
        }
    }
}

fn dead(graph: &Graph, marked: &[bool], value: &Value) -> bool {
    value_address(value)
        .and_then(|address| graph.target(address))
        .is_some_and(|target| !marked[target])
}

fn clear_weak_entries(graph: &Graph, marked: &[bool]) {
    for (position, object) in graph.objects.iter().enumerate() {
        let Object::Table(table) = object else {
            continue;
        };

        if !marked[position] {
            continue;
        }

        let mode = weakness(&table.borrow());

        if !mode.keys && !mode.values {
            continue;
        }

        let mut doomed = Vec::new();
        table.borrow().visit_slots(|key, value| {
            if (mode.keys && dead(graph, marked, key))
                || (mode.values && dead(graph, marked, value))
            {
                doomed.push(key.clone());
            }
        });
        let mut table = table.borrow_mut();

        for key in doomed {
            let _ = table.set(key, Value::Nil);
        }
    }
}

fn clear_garbage(graph: &Graph, marked: &[bool]) -> usize {
    let mut released_tables = Vec::new();
    let mut released_values = Vec::new();
    let mut cleared = 0;

    for (position, object) in graph.objects.iter().enumerate() {
        if marked[position] {
            continue;
        }

        cleared += 1;

        match object {
            Object::Table(table) => released_tables.push(std::mem::take(&mut *table.borrow_mut())),
            Object::Cell(cell) => {
                released_values.push(std::mem::replace(
                    &mut *cell.borrow_mut(),
                    Upvalue::Closed(Value::Nil),
                ));
            }
            Object::Thread(thread) => thread.borrow_mut().release(),
            Object::Closure(_) | Object::Native(_) => {}
        }
    }

    drop(released_values);
    drop(released_tables);
    cleared
}
