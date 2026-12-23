use std::collections::{HashMap, HashSet, VecDeque};

use crate::load::Proto;
use crate::shared::ProtoRef;
use crate::text::Str;
use crate::value::{Kind, TableRef, Value};
use crate::vm::{Frame, Vm, called_name};

const MOST_FRAMES: usize = 12;
const MOST_LOCALS: usize = 12;
const MOST_TABLES: usize = 5;
const MOST_VISITED: usize = 200_000;
const DEEPEST_NAME: usize = 4;
const INTERNAL_LOCAL: u8 = b'(';

/// A variable of a failed function. Its value is never kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TracedLocal {
    pub name: Str,
    pub kind: &'static str,
}

#[derive(Clone, Debug)]
pub struct TracedFrame {
    pub source: Str,
    pub line: i32,
    pub name: Option<Str>,
    pub line_defined: i32,
    pub locals: Vec<TracedLocal>,
}

/// Tables reached by the same name. Keys that aren't written in the program show as `[*]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldTables {
    pub name: String,
    pub count: usize,
    pub entries: usize,
    pub bytes: usize,
}

/// Where an error that nothing caught was raised, innermost function first.
#[derive(Clone, Debug, Default)]
pub struct Trace {
    pub frames: Vec<TracedFrame>,
    pub left_out: usize,
    pub largest_tables: Vec<HeldTables>,
}

/// The message is kept so that no later one can take its address.
pub(crate) struct Raised {
    error: usize,
    _message: Option<Str>,
    trace: Trace,
}

impl Raised {
    fn is_for(&self, error: &Value) -> bool {
        self.error == error.identity()
    }
}

fn traced_locals(proto: &Proto, pc: usize, registers: &[Value]) -> Vec<TracedLocal> {
    proto
        .active_locals(pc)
        .enumerate()
        .filter(|(_, name)| name.first() != Some(&INTERNAL_LOCAL))
        .take(MOST_LOCALS)
        .map(|(register, name)| TracedLocal {
            name: name.clone(),
            kind: registers.get(register).map_or("nil", Value::type_name),
        })
        .collect()
}

fn traced(frames: &[Frame], stack: &[Value], index: usize) -> TracedFrame {
    let frame = &frames[index];
    let proto = &frame.closure.proto;

    TracedFrame {
        source: proto.source.clone(),
        line: proto.running_line(frame.pc).unwrap_or(-1),
        name: called_name(frames, index)
            .filter(|_| frame.answers(&frames[index - 1]))
            .map(|(name, _)| name),
        line_defined: proto.line_defined,
        locals: traced_locals(
            proto,
            frame.pc.saturating_sub(1),
            stack.get(frame.base..).unwrap_or_default(),
        ),
    }
}

impl Trace {
    fn add(&mut self, frames: &[Frame], stack: &[Value]) {
        let shown = frames.len().min(MOST_FRAMES - self.frames.len());
        self.left_out += frames.len() - shown;
        self.frames.extend(
            (0..frames.len())
                .rev()
                .take(shown)
                .map(|index| traced(frames, stack, index)),
        );
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Step {
    Name(Str),
    Unwritten,
}

struct Place {
    name: String,
    depth: usize,
    count: usize,
    entries: usize,
    bytes: usize,
}

/// Names tables by the variables and written keys that lead to them.
#[derive(Default)]
struct Search {
    written: HashSet<Str>,
    places: Vec<Place>,
    known: HashMap<(Option<usize>, Step), usize>,
    seen: HashSet<usize>,
    waiting: VecDeque<(TableRef, usize)>,
}

impl Search {
    fn read_constants(&mut self, proto: &ProtoRef, read: &mut HashSet<*const Proto>) {
        let mut unread = vec![proto.clone()];

        while let Some(proto) = unread.pop() {
            if !read.insert(ProtoRef::as_ptr(&proto)) {
                continue;
            }

            for constant in &proto.constants {
                if let Kind::Str(text) = constant.kind() {
                    self.written.insert(Str::clone(&text));
                }
            }

            unread.extend(proto.protos.iter().cloned());
        }
    }

    fn place(&mut self, parent: Option<usize>, step: Step) -> usize {
        if let Some(parent) = parent.filter(|parent| self.places[*parent].depth >= DEEPEST_NAME) {
            return parent;
        }

        if let Some(known) = self.known.get(&(parent, step.clone())) {
            return *known;
        }

        let owner = parent.map(|parent| &self.places[parent]);
        let name = match (&step, owner) {
            (Step::Name(name), None) => String::from_utf8_lossy(name).into_owned(),
            (Step::Name(name), Some(owner)) => {
                format!("{}.{}", owner.name, String::from_utf8_lossy(name))
            }
            (Step::Unwritten, owner) => {
                format!("{}[*]", owner.map_or("", |owner| owner.name.as_str()))
            }
        };
        let depth = owner.map_or(1, |owner| owner.depth + 1);
        self.places.push(Place {
            name,
            depth,
            count: 0,
            entries: 0,
            bytes: 0,
        });
        self.known.insert((parent, step), self.places.len() - 1);

        self.places.len() - 1
    }

    fn find(&mut self, parent: Option<usize>, step: impl FnOnce(&Search) -> Step, value: &Value) {
        let Kind::Table(table) = value.kind() else {
            return;
        };

        if self.seen.len() >= MOST_VISITED || !self.seen.insert(value.identity()) {
            return;
        }

        let step = step(self);
        let place = self.place(parent, step);
        self.waiting.push_back((TableRef::clone(&table), place));
    }

    fn find_named(&mut self, name: &Str, value: &Value) {
        if name.first() != Some(&INTERNAL_LOCAL) {
            self.find(None, |_| Step::Name(name.clone()), value);
        }
    }

    fn step_to(&self, key: &Value) -> Step {
        match key.kind() {
            Kind::Str(text) if self.written.contains(&*text) => Step::Name(Str::clone(&text)),
            _ => Step::Unwritten,
        }
    }

    fn measure(&mut self) {
        while let Some((table, place)) = self.waiting.pop_front() {
            let Ok(borrowed) = table.try_borrow() else {
                continue;
            };
            let mut entries = 0;

            borrowed.visit_slots(|key, value| {
                if !value.is_nil() {
                    entries += 1;
                    self.find(Some(place), |search| search.step_to(key), value);
                }
            });

            let measured = &mut self.places[place];
            measured.count += 1;
            measured.entries += entries;
            measured.bytes += crate::gc::table_bytes(&borrowed);
        }
    }

    fn largest(mut self) -> Vec<HeldTables> {
        self.measure();
        self.places
            .sort_by_key(|place| std::cmp::Reverse(place.bytes));
        self.places
            .into_iter()
            .filter(|place| place.count > 0)
            .take(MOST_TABLES)
            .map(|place| HeldTables {
                name: place.name,
                count: place.count,
                entries: place.entries,
                bytes: place.bytes,
            })
            .collect()
    }
}

impl Vm {
    fn each_stack(&self, mut visit: impl FnMut(&[Frame], &[Value])) {
        visit(&self.frames, &self.stack);

        for resumer in self.resumers.iter().rev() {
            if let Ok(resumer) = resumer.try_borrow() {
                resumer.with_frames(&mut visit);
            }
        }
    }

    fn largest_tables(&self) -> Vec<HeldTables> {
        let mut search = Search::default();
        let mut read = HashSet::new();
        let closures = self.heap.live_closures();

        for closure in &closures {
            search.read_constants(&closure.proto, &mut read);
        }

        self.each_stack(|frames, stack| {
            for frame in frames.iter().rev() {
                let proto = &frame.closure.proto;
                let registers = stack.get(frame.base..).unwrap_or_default();

                for (name, value) in proto
                    .active_locals(frame.pc.saturating_sub(1))
                    .zip(registers)
                {
                    search.find_named(name, value);
                }
            }
        });

        for closure in &closures {
            for number in 1..=closure.upvalues.len() {
                if let Some((name, value)) = self.upvalue(closure, number) {
                    search.find_named(&name, &value);
                }
            }
        }

        search.find(
            None,
            |_| Step::Name(Str::from(&b"_G"[..])),
            &Value::Table(self.globals.clone()),
        );
        search.largest()
    }

    /// Remembers the functions that are running, before `error` takes them off the stack.
    #[cold]
    pub(crate) fn keep_trace(&mut self, error: &Value) {
        let is_known = |raised: &Raised| raised.is_for(error);

        if self.raised.as_ref().is_some_and(is_known) || self.frames.iter().any(Frame::catches) {
            return;
        }

        let mut trace = Trace::default();
        self.each_stack(|frames, stack| trace.add(frames, stack));

        if crate::memory::is_memory_error(error) {
            trace.largest_tables = self.largest_tables();
        }

        self.raised = Some(Raised {
            error: error.identity(),
            _message: match error.kind() {
                Kind::Str(message) => Some(Str::clone(&message)),
                _ => None,
            },
            trace,
        });
    }

    /// Takes the trace kept for `error`, and forgets any other.
    pub fn take_trace(&mut self, error: &Value) -> Option<Trace> {
        self.raised
            .take()
            .filter(|raised| raised.is_for(error))
            .map(|raised| raised.trace)
    }

    /// The program and line that is running now.
    pub fn running_place(&self) -> Option<(Str, i32)> {
        let frame = self.frames.last()?;
        let proto = &frame.closure.proto;

        Some((proto.source.clone(), proto.running_line(frame.pc)?))
    }
}
