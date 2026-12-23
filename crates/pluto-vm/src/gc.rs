use crate::value::Kind;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use crate::memory::Account;
use crate::table::Table;
use crate::text::Str;
use crate::value::{Closure, Graveyard, TableRef, Upvalue, Userdata, Value};
use crate::vm::{Coroutine, Vm};

const FIRST_THRESHOLD: usize = 4096;
const GROWTH: usize = 2;

#[derive(Default)]
pub(crate) struct Heap {
    tables: Vec<Weak<RefCell<Table>>>,
    closures: Vec<Weak<Closure>>,
    cells: Vec<Weak<RefCell<Upvalue>>>,
    finalizable: Vec<TableRef>,
    allocated: usize,
    threshold: usize,
    pub(crate) due: bool,
    pub(crate) account: Account,
    graveyard: Graveyard,
}

impl Heap {
    fn allocated(&mut self) {
        self.allocated += 1;
        if self.allocated >= self.threshold.max(FIRST_THRESHOLD) || self.account.is_over() {
            self.due = true;
        }
    }

    pub(crate) fn track_table(&mut self, table: &TableRef) {
        self.tables.push(Rc::downgrade(table));
        self.allocated();
    }

    pub(crate) fn track_closure(&mut self, closure: &Rc<Closure>) {
        self.closures.push(Rc::downgrade(closure));
        self.allocated();
    }

    pub(crate) fn track_cell(&mut self, cell: &Rc<RefCell<Upvalue>>) {
        self.cells.push(Rc::downgrade(cell));
        self.allocated();
    }

    pub(crate) fn finalize_later(&mut self, table: &TableRef) {
        if !self
            .finalizable
            .iter()
            .any(|known| Rc::ptr_eq(known, table))
        {
            self.finalizable.push(table.clone());
        }
    }

    pub(crate) fn new_objects(&self) -> usize {
        self.allocated
    }
}

#[derive(Clone)]
enum Object {
    Table(TableRef),
    Closure(Rc<Closure>),
    Cell(Rc<RefCell<Upvalue>>),
    Thread(Rc<RefCell<Coroutine>>),
}

impl Object {
    fn address(&self) -> usize {
        match self {
            Object::Table(table) => Rc::as_ptr(table) as *const u8 as usize,
            Object::Closure(closure) => Rc::as_ptr(closure) as *const u8 as usize,
            Object::Cell(cell) => Rc::as_ptr(cell) as *const u8 as usize,
            Object::Thread(thread) => Rc::as_ptr(thread) as *const u8 as usize,
        }
    }

    fn bytes(&self) -> usize {
        match self {
            Object::Table(table) => {
                let Ok(table) = table.try_borrow() else {
                    return 0;
                };
                let mut bytes = table.bytes();
                table.visit_slots(|key, value| {
                    bytes += value_bytes(key) + value_bytes(value) - 2 * size_of::<Value>();
                });
                bytes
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
        }
    }

    fn strong(&self) -> usize {
        match self {
            Object::Table(table) => Rc::strong_count(table),
            Object::Closure(closure) => Rc::strong_count(closure),
            Object::Cell(cell) => Rc::strong_count(cell),
            Object::Thread(thread) => Rc::strong_count(thread),
        }
    }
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

struct Edges {
    strong: Vec<usize>,
    weak_keys: Vec<(usize, Option<usize>)>,
    weak_values: Vec<usize>,
    thread_ids: Vec<usize>,
}

impl Edges {
    fn new() -> Edges {
        Edges {
            strong: Vec::new(),
            weak_keys: Vec::new(),
            weak_values: Vec::new(),
            thread_ids: Vec::new(),
        }
    }

    fn counted(&self) -> impl Iterator<Item = usize> + '_ {
        self.strong
            .iter()
            .copied()
            .chain(self.weak_values.iter().copied())
            .chain(self.weak_keys.iter().map(|(key, _)| *key))
            .chain(self.weak_keys.iter().filter_map(|(_, value)| *value))
    }
}

fn table_edges(table: &Table) -> Edges {
    let mut edges = Edges::new();
    let mode = weakness(table);

    if let Some(meta) = &table.meta {
        edges.strong.push(Rc::as_ptr(meta) as *const u8 as usize);
    }

    table.visit_slots(|key, value| {
        let key = value_address(key);
        let value = value_address(value);

        match (mode.keys, mode.values) {
            (false, false) => edges.strong.extend(key.into_iter().chain(value)),
            (false, true) => {
                edges.strong.extend(key);
                edges.weak_values.extend(value);
            }
            (true, false) => match key {
                Some(key) => edges.weak_keys.push((key, value)),
                None => edges.strong.extend(value),
            },
            (true, true) => {
                edges.weak_values.extend(key.into_iter().chain(value));
            }
        }
    });

    edges
}

fn object_edges(object: &Object) -> Option<Edges> {
    let mut edges = Edges::new();

    match object {
        Object::Table(table) => return table.try_borrow().ok().map(|table| table_edges(&table)),
        Object::Closure(closure) => edges.strong.extend(
            closure
                .upvalues
                .iter()
                .map(|cell| Rc::as_ptr(cell) as *const u8 as usize),
        ),
        Object::Cell(cell) => match &*cell.try_borrow().ok()? {
            Upvalue::Closed(value) => edges.strong.extend(value_address(value)),
            Upvalue::Open(thread, _) => edges.thread_ids.push(*thread),
        },
        Object::Thread(thread) => {
            let thread = thread.try_borrow().ok()?;
            let found = RefCell::new(Vec::new());
            thread.visit_references(
                &mut |value| found.borrow_mut().extend(value_address(value)),
                &mut |closure| {
                    found
                        .borrow_mut()
                        .push(Rc::as_ptr(closure) as *const u8 as usize)
                },
                &mut |cell| {
                    found
                        .borrow_mut()
                        .push(Rc::as_ptr(cell) as *const u8 as usize)
                },
            );
            edges.strong = found.into_inner();
        }
    }

    Some(edges)
}

struct Graph {
    objects: Vec<Object>,
    index: HashMap<usize, usize>,
    edges: Vec<Edges>,
    threads: HashMap<usize, usize>,
}

impl Graph {
    fn target(&self, address: usize) -> Option<usize> {
        self.index.get(&address).copied()
    }
}

fn prune<T: ?Sized>(list: &mut Vec<Weak<T>>) -> Vec<Rc<T>> {
    list.retain(|weak| weak.strong_count() > 0);
    list.iter().filter_map(Weak::upgrade).collect()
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
        let mut objects: Vec<Object> = Vec::new();
        objects.extend(prune(&mut self.heap.tables).into_iter().map(Object::Table));
        objects.extend(
            prune(&mut self.heap.closures)
                .into_iter()
                .map(Object::Closure),
        );
        objects.extend(prune(&mut self.heap.cells).into_iter().map(Object::Cell));
        let mut threads = HashMap::new();
        for (id, weak) in self.threads.iter().enumerate() {
            if let Some(thread) = weak.upgrade()
                && id != 0
            {
                threads.insert(id, objects.len());
                objects.push(Object::Thread(thread));
            }
        }

        let index: HashMap<usize, usize> = objects
            .iter()
            .enumerate()
            .map(|(position, object)| (object.address(), position))
            .collect();
        let edges = objects
            .iter()
            .map(object_edges)
            .collect::<Option<Vec<_>>>()?;

        Some(Graph {
            objects,
            index,
            edges,
            threads,
        })
    }

    pub fn collect_garbage(&mut self) -> usize {
        self.clear_dead_stack(true);
        self.collect()
    }

    pub(crate) fn collect_at_allocation(&mut self) -> usize {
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

    fn collect(&mut self) -> usize {
        self.heap.due = false;
        self.heap.allocated = 0;
        let Some(graph) = self.heap_graph() else {
            return 0;
        };
        let Some(mut marked) = self.reachable(&graph) else {
            return 0;
        };

        let mut finalize = Vec::new();
        self.heap.finalizable.retain(|table| {
            let address = Rc::as_ptr(table) as *const u8 as usize;
            let unreachable = graph
                .target(address)
                .is_some_and(|position| !marked[position]);
            if unreachable {
                finalize.push(table.clone());
            }
            !unreachable
        });
        let resurrected: Vec<usize> = finalize
            .iter()
            .filter_map(|table| graph.target(Rc::as_ptr(table) as *const u8 as usize))
            .collect();
        mark_from(&graph, &mut marked, resurrected, true);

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

        for edges in &graph.edges {
            for address in edges.counted() {
                if let Some(target) = graph.target(address) {
                    references[target] -= 1;
                }
            }
        }

        if references.iter().any(|count| *count < 0) {
            return None;
        }

        let mut marked = vec![false; graph.objects.len()];
        let roots = (0..graph.objects.len())
            .filter(|position| references[*position] > 0)
            .collect();
        mark_from(graph, &mut marked, roots, false);
        Some(marked)
    }
}

fn mark_from(graph: &Graph, marked: &mut [bool], roots: Vec<usize>, through_weak: bool) {
    let mut queue = roots;

    loop {
        while let Some(position) = queue.pop() {
            if std::mem::replace(&mut marked[position], true) {
                continue;
            }

            let edges = &graph.edges[position];
            let mut push = |address: usize| {
                if let Some(target) = graph.target(address)
                    && !marked[target]
                {
                    queue.push(target);
                }
            };
            edges.strong.iter().copied().for_each(&mut push);
            if through_weak {
                edges.counted().for_each(&mut push);
            }
            for thread in &edges.thread_ids {
                if let Some(target) = graph.threads.get(thread)
                    && !marked[*target]
                {
                    queue.push(*target);
                }
            }
        }

        for (position, edges) in graph.edges.iter().enumerate() {
            if !marked[position] {
                continue;
            }
            for (key, value) in &edges.weak_keys {
                let key_alive = graph.target(*key).is_none_or(|target| marked[target]);
                if let Some(value) = value
                    && key_alive
                    && let Some(target) = graph.target(*value)
                    && !marked[target]
                {
                    queue.push(target);
                }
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
            Object::Closure(_) => {}
        }
    }

    drop(released_values);
    drop(released_tables);
    cleared
}
