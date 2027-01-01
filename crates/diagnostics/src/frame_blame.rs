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

/// How long frames are still counted after a list last said that it moves.
const LINGER: Duration = Duration::from_millis(400);

/// After how long a display link that never called counts as gone.
const LOST: Duration = Duration::from_secs(2);

static RECORDING: AtomicBool = AtomicBool::new(false);
static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static SCROLLING: AtomicBool = AtomicBool::new(false);
static SCROLLS: Mutex<Option<Scrolls>> = Mutex::new(None);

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
    measured: Duration,
    longest: Duration,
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
            measured: Duration::ZERO,
            longest: Duration::ZERO,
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

    fn tick(&mut self, now: Instant, budget: Option<Duration>) {
        let Some(previous) = self.last_tick.replace(now) else {
            return;
        };

        let interval = now.saturating_duration_since(previous);
        self.frames += 1;
        self.measured += interval;
        self.longest = self.longest.max(interval);

        if self.intervals.len() == BUDGET_WINDOW {
            self.intervals.pop_front();
        }

        self.intervals.push_back(interval);

        let budget = budget.unwrap_or_else(|| self.budget());

        if interval.as_secs_f64() > budget.as_secs_f64() * DROPPED_FACTOR {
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

    /// Goes on after a pause that is nobody's fault.
    fn resume(&mut self) {
        self.last_tick = None;
        self.runs.clear();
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

/// The frames drawn while a list moved, since Discord started.
struct Scrolls {
    session: Session,
    until: Instant,
}

/// How smooth scrolling has been since Discord started.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Smoothness {
    pub frames: u64,
    pub late: u64,
    pub scrolled: Duration,
    pub longest: Duration,
    /// The addons whose code ran in late frames, the one that took longest first, with how long and in how many.
    pub culprits: Vec<(String, Duration, u64)>,
}

impl Smoothness {
    pub fn late_percent(&self) -> f64 {
        if self.frames == 0 {
            return 0.0;
        }

        self.late as f64 * 100.0 / self.frames as f64
    }
}

impl Session {
    fn smoothness(&self) -> Smoothness {
        let mut culprits: BTreeMap<&str, (Duration, u64)> = BTreeMap::new();

        for ((plugin, _), blame) in &self.blame {
            let (time, frames) = culprits.entry(plugin).or_default();
            *time += blame.overlap;
            *frames = (*frames).max(blame.frames);
        }

        let mut culprits: Vec<(String, Duration, u64)> = culprits
            .into_iter()
            .map(|(plugin, (time, frames))| (plugin.to_owned(), time, frames))
            .collect();
        culprits.sort_by_key(|(_, time, _)| std::cmp::Reverse(*time));

        Smoothness {
            frames: self.frames,
            late: self.dropped,
            scrolled: self.measured,
            longest: self.longest,
            culprits,
        }
    }
}

fn scrolls() -> std::sync::MutexGuard<'static, Option<Scrolls>> {
    SCROLLS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A list moves. Returns whether somebody must start calling [`scroll_frame`] for every frame.
pub fn scrolling_at(now: Instant) -> bool {
    let mut scrolls = scrolls();
    let kept = scrolls.get_or_insert_with(|| Scrolls {
        session: Session::new(now),
        until: now,
    });
    let is_counted =
        SCROLLING.load(Ordering::Relaxed) && now.saturating_duration_since(kept.until) < LOST;
    kept.until = now + LINGER;

    if !is_counted {
        kept.session.resume();
        SCROLLING.store(true, Ordering::Relaxed);
    }

    !is_counted
}

/// A list came to rest.
pub fn settled_at(now: Instant) {
    if SCROLLING.load(Ordering::Relaxed)
        && let Some(scrolls) = scrolls().as_mut()
    {
        scrolls.until = scrolls.until.min(now);
    }
}

/// Counts a frame that had `budget` to be drawn. Returns whether the next one counts too.
pub fn scroll_frame_at(now: Instant, budget: Duration) -> bool {
    let mut scrolls = scrolls();

    let Some(scrolls) = scrolls
        .as_mut()
        .filter(|scrolls| now <= scrolls.until && SCROLLING.load(Ordering::Relaxed))
    else {
        SCROLLING.store(false, Ordering::Relaxed);
        return false;
    };

    scrolls.session.tick(now, Some(budget.max(MINIMUM_BUDGET)));

    true
}

pub fn scroll_frame(budget: Duration) -> bool {
    scroll_frame_at(Instant::now(), budget)
}

pub fn smoothness() -> Smoothness {
    scrolls()
        .as_ref()
        .map(|scrolls| scrolls.session.smoothness())
        .unwrap_or_default()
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
        session.tick(now, None);
    }
}

pub fn tick() {
    tick_at(Instant::now());
}

pub fn record_run(plugin: &str, stage: &str, start: Instant, end: Instant) {
    let run = || Run {
        plugin: plugin.to_owned(),
        stage: stage.to_owned(),
        start,
        end,
    };

    if recording()
        && let Some(session) = session().as_mut()
    {
        session.record(run());
    }

    if SCROLLING.load(Ordering::Relaxed)
        && let Some(scrolls) = scrolls().as_mut()
        && start <= scrolls.until
    {
        scrolls.session.record(run());
    }
}
