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

    json!({"traceEvents": events, "displayTimeUnit": "ms"})
}
