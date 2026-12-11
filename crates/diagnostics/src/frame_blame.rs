use std::collections::BTreeMap;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const RUN_CAPACITY: usize = 4096;
const BUDGET_WINDOW: usize = 120;
const DROPPED_FACTOR: f64 = 1.5;
const MINIMUM_BUDGET: Duration = Duration::from_millis(4);
const REPORTED_CULPRITS: usize = 20;

static RECORDING: AtomicBool = AtomicBool::new(false);
static SESSION: Mutex<Option<Session>> = Mutex::new(None);

struct Run {
    plugin: String,
    stage: String,
    start: Instant,
    end: Instant,
}

#[derive(Default)]
struct Blame {
    frames: u64,
    overlap: Duration,
}

struct Session {
    started: Instant,
    last_tick: Option<Instant>,
    intervals: VecDeque<Duration>,
    runs: VecDeque<Run>,
    frames: u64,
    dropped: u64,
    unattributed: u64,
    dropped_time: Duration,
    blame: BTreeMap<(String, String), Blame>,
}

impl Session {
    fn new(now: Instant) -> Self {
        Self {
            started: now,
            last_tick: None,
            intervals: VecDeque::with_capacity(BUDGET_WINDOW),
            runs: VecDeque::with_capacity(RUN_CAPACITY),
            frames: 0,
            dropped: 0,
            unattributed: 0,
            dropped_time: Duration::ZERO,
            blame: BTreeMap::new(),
        }
    }

    fn budget(&self) -> Duration {
        let mut sorted: Vec<Duration> = self.intervals.iter().copied().collect();
        sorted.sort_unstable();
        sorted
            .get(sorted.len() / 2)
            .copied()
            .unwrap_or(MINIMUM_BUDGET)
            .max(MINIMUM_BUDGET)
    }

    fn tick(&mut self, now: Instant) {
        let Some(previous) = self.last_tick.replace(now) else {
            return;
        };

        let interval = now.saturating_duration_since(previous);
        self.frames += 1;

        if self.intervals.len() == BUDGET_WINDOW {
            self.intervals.pop_front();
        }

        self.intervals.push_back(interval);

        if interval.as_secs_f64() > self.budget().as_secs_f64() * DROPPED_FACTOR {
            self.blame_window(previous, now);
        }

        self.runs.retain(|run| run.end > previous);
    }

    fn blame_window(&mut self, from: Instant, to: Instant) {
        self.dropped += 1;
        self.dropped_time += to.saturating_duration_since(from);
        let mut culprits: BTreeMap<(String, String), Duration> = BTreeMap::new();

        for run in &self.runs {
            let start = run.start.max(from);
            let end = run.end.min(to);

            if end > start {
                *culprits
                    .entry((run.plugin.clone(), run.stage.clone()))
                    .or_default() += end - start;
            }
        }

        if culprits.is_empty() {
            self.unattributed += 1;
        }

        for (key, overlap) in culprits {
            let blame = self.blame.entry(key).or_default();
            blame.frames += 1;
            blame.overlap += overlap;
        }
    }

    fn record(&mut self, run: Run) {
        if self.runs.len() == RUN_CAPACITY {
            self.runs.pop_front();
        }

        self.runs.push_back(run);
    }

    fn report(&self, now: Instant) -> Value {
        let mut culprits: Vec<(&(String, String), &Blame)> = self.blame.iter().collect();
        culprits.sort_by_key(|culprit| std::cmp::Reverse(culprit.1.overlap));
        let culprits: Vec<Value> = culprits
            .into_iter()
            .take(REPORTED_CULPRITS)
            .map(|((plugin, stage), blame)| {
                json!({ "plugin": plugin, "stage": stage, "frames": blame.frames, "ms": milliseconds(blame.overlap) })
            })
            .collect();
        json!({
            "seconds": now.saturating_duration_since(self.started).as_secs_f64(),
            "frames": self.frames,
            "dropped": self.dropped,
            "droppedMs": milliseconds(self.dropped_time),
            "budgetMs": milliseconds(self.budget()),
            "unattributed": self.unattributed,
            "culprits": culprits,
        })
    }
}

fn milliseconds(duration: Duration) -> f64 {
    (duration.as_secs_f64() * 1_000_000.0).round() / 1000.0
}

fn session() -> std::sync::MutexGuard<'static, Option<Session>> {
    SESSION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn recording() -> bool {
    RECORDING.load(Ordering::Relaxed)
}

pub fn start() {
    *session() = Some(Session::new(Instant::now()));
    RECORDING.store(true, Ordering::Relaxed);
}

pub fn stop() -> Value {
    RECORDING.store(false, Ordering::Relaxed);
    session()
        .take()
        .map_or(Value::Null, |session| session.report(Instant::now()))
}

pub fn tick_at(now: Instant) {
    if !recording() {
        return;
    }

    if let Some(session) = session().as_mut() {
        session.tick(now);
    }
}

pub fn tick() {
    tick_at(Instant::now());
}

pub fn record_run(plugin: &str, stage: &str, start: Instant, end: Instant) {
    if !recording() {
        return;
    }

    if let Some(session) = session().as_mut() {
        session.record(Run {
            plugin: plugin.to_owned(),
            stage: stage.to_owned(),
            start,
            end,
        });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn astral_frame_tick() {
    tick();
}
