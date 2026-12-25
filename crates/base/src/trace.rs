use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const CAPACITY: usize = 4096;
const WINDOW: Duration = Duration::from_secs(60);

struct Span {
    name: String,
    start: Duration,
    duration: Duration,
    thread: u64,
}

static ORIGIN: OnceLock<Instant> = OnceLock::new();
static SPANS: Mutex<Vec<Span>> = Mutex::new(Vec::new());
static NEXT_THREAD: AtomicU64 = AtomicU64::new(1);
static THREAD_NAMES: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());
static RUNTIME: Mutex<Vec<Busy>> = Mutex::new(Vec::new());
static RUNTIME_NAMES: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());
static SAMPLING_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);

const RUNTIME_PROCESS: u64 = 2;
const RUNTIME_CAPACITY: usize = 16_384;
const MAX_SAMPLING: Duration = Duration::from_secs(15);

struct Busy {
    thread: u64,
    start: Duration,
    duration: Duration,
    cpu: Duration,
}

#[derive(Clone, Copy)]
struct Open {
    thread: u64,
    start: Duration,
    end: Duration,
    cpu: Duration,
}

thread_local! {
    static THREAD: Cell<u64> = const { Cell::new(0) };
}

pub struct Guard {
    name: Option<String>,
    started: Instant,
}

fn origin() -> Instant {
    *ORIGIN.get_or_init(Instant::now)
}

fn recording() -> bool {
    origin().elapsed() < WINDOW
        || SAMPLING_UNTIL
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some_and(|until| Instant::now() < until)
}

fn close(open: Open, busy: &mut Vec<Busy>) {
    if busy.len() < RUNTIME_CAPACITY {
        busy.push(Busy {
            thread: open.thread,
            start: open.start,
            duration: open.end.saturating_sub(open.start),
            cpu: open.cpu,
        });
    }
}

fn remember_names(threads: &[crate::thread_samples::ThreadTime]) {
    let mut names = RUNTIME_NAMES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    for thread in threads {
        if !names.iter().any(|(id, _)| *id == thread.id) {
            let name = if thread.name.is_empty() {
                format!("thread {}", thread.id)
            } else {
                thread.name.clone()
            };

            names.push((thread.id, name));
        }
    }
}

pub fn sample_threads(length: Duration, interval: Duration) {
    let length = length.min(MAX_SAMPLING);
    let stop = Instant::now() + length;
    *SAMPLING_UNTIL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(stop);
    RUNTIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
    let mut previous: std::collections::HashMap<u64, Duration> = crate::thread_samples::threads()
        .into_iter()
        .map(|thread| (thread.id, thread.cpu))
        .collect();
    let mut open: std::collections::HashMap<u64, Open> = std::collections::HashMap::new();
    let mut finished = Vec::new();
    let mut tick = origin().elapsed();

    while Instant::now() < stop {
        std::thread::sleep(interval);
        let now = origin().elapsed();
        let threads = crate::thread_samples::threads();
        remember_names(&threads);

        for thread in &threads {
            let before = previous.get(&thread.id).copied().unwrap_or(thread.cpu);
            let used = thread.cpu.saturating_sub(before);

            if used.is_zero() {
                if let Some(ended) = open.remove(&thread.id) {
                    close(ended, &mut finished);
                }

                continue;
            }

            open.entry(thread.id)
                .and_modify(|busy| {
                    busy.end = now;
                    busy.cpu += used;
                })
                .or_insert(Open {
                    thread: thread.id,
                    start: tick,
                    end: now,
                    cpu: used,
                });
        }

        previous = threads
            .into_iter()
            .map(|thread| (thread.id, thread.cpu))
            .collect();
        tick = now;
    }

    for (_, ended) in open {
        close(ended, &mut finished);
    }

    RUNTIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .extend(finished);
}

fn thread_number() -> u64 {
    THREAD.with(|cell| {
        if cell.get() == 0 {
            let number = NEXT_THREAD.fetch_add(1, Ordering::Relaxed);
            let current = std::thread::current();
            let name = current
                .name()
                .map_or_else(|| format!("thread {number}"), str::to_owned);
            THREAD_NAMES
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push((number, name));
            cell.set(number);
        }

        cell.get()
    })
}

pub fn begin() {
    origin();
}

pub fn span(name: &str) -> Guard {
    Guard {
        name: recording().then(|| name.to_owned()),
        started: Instant::now(),
    }
}

pub fn span_with(name: &str, detail: &str) -> Guard {
    Guard {
        name: recording().then(|| format!("{name} {detail}")),
        started: Instant::now(),
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        let Some(name) = self.name.take() else { return };

        let span = Span {
            name,
            start: self.started.saturating_duration_since(origin()),
            duration: self.started.elapsed(),
            thread: thread_number(),
        };

        let mut spans = SPANS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if spans.len() < CAPACITY {
            spans.push(span);
        }
    }
}

fn micros(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}

pub fn chrome_trace() -> Value {
    let spans = SPANS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let names = THREAD_NAMES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut events: Vec<Value> = names
        .iter()
        .map(|(thread, name)| json!({"name": "thread_name", "ph": "M", "pid": 1, "tid": thread, "args": {"name": name}}))
        .collect();
    events.extend(spans.iter().map(|span| {
        json!({
            "name": span.name,
            "cat": "astral",
            "ph": "X",
            "ts": micros(span.start),
            "dur": micros(span.duration),
            "pid": 1,
            "tid": span.thread,
        })
    }));

    let runtime_names = RUNTIME_NAMES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    if !runtime_names.is_empty() {
        events.push(json!({"name": "process_name", "ph": "M", "pid": RUNTIME_PROCESS, "args": {"name": "runtime threads"}}));
    }

    events.extend(runtime_names.iter().map(|(thread, name)| {
        json!({"name": "thread_name", "ph": "M", "pid": RUNTIME_PROCESS, "tid": thread, "args": {"name": name}})
    }));
    events.extend(
        RUNTIME
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .map(|busy| {
                json!({
                    "name": "busy",
                    "cat": "runtime",
                    "ph": "X",
                    "ts": micros(busy.start),
                    "dur": micros(busy.duration),
                    "pid": RUNTIME_PROCESS,
                    "tid": busy.thread,
                    "args": {"cpuMs": busy.cpu.as_secs_f64() * 1000.0},
                })
            }),
    );

    json!({"traceEvents": events, "displayTimeUnit": "ms"})
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phase {
    pub name: String,
    pub thread: u64,
    pub start: Duration,
    pub duration: Duration,
}

impl Phase {
    fn end(&self) -> Duration {
        self.start + self.duration
    }

    fn inside(&self, other: &Phase) -> bool {
        self.thread == other.thread
            && other.duration > self.duration
            && other.start <= self.start
            && self.end() <= other.end()
    }
}

pub fn mark(name: &str) {
    if !recording() {
        return;
    }

    let span = Span {
        name: name.to_owned(),
        start: Instant::now().saturating_duration_since(origin()),
        duration: Duration::ZERO,
        thread: thread_number(),
    };
    let mut spans = SPANS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    if spans.len() < CAPACITY {
        spans.push(span);
    }
}

pub fn outermost(phases: &[Phase], shortest: Duration) -> Vec<Phase> {
    let mut kept: Vec<Phase> = phases
        .iter()
        .filter(|phase| phase.duration.is_zero() || phase.duration >= shortest)
        .filter(|phase| !phases.iter().any(|other| phase.inside(other)))
        .cloned()
        .collect();
    kept.sort_by_key(|phase| phase.start);
    kept
}

pub fn recorded_phases() -> Vec<Phase> {
    SPANS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .map(|span| Phase {
            name: span.name.clone(),
            thread: span.thread,
            start: span.start,
            duration: span.duration,
        })
        .collect()
}
