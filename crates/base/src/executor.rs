use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, VecDeque};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const MAX_WORKERS: usize = 16;
const IDLE_WORKERS: usize = 2;
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);

struct Job {
    name: &'static str,
    run: Box<dyn FnOnce() + Send + 'static>,
}

impl Job {
    fn new<T, F: FnOnce() -> T + Send + 'static>(run: F) -> Self {
        Self {
            name: core::any::type_name::<F>(),
            run: Box::new(move || {
                run();
            }),
        }
    }

    fn then_next_of(self, lane: String) -> Self {
        let run = self.run;

        Self {
            name: self.name,
            run: Box::new(move || {
                run();
                run_next(lane);
            }),
        }
    }

    fn run(self) {
        crate::running_task::run(self.name, self.run);
    }
}

struct Pool {
    queue: VecDeque<Job>,
    workers: usize,
    idle: usize,
}

struct Delayed {
    due: Instant,
    order: u64,
    job: Job,
}

impl PartialEq for Delayed {
    fn eq(&self, other: &Self) -> bool {
        (self.due, self.order) == (other.due, other.order)
    }
}

impl Eq for Delayed {}

impl PartialOrd for Delayed {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Delayed {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.due, self.order).cmp(&(other.due, other.order))
    }
}

struct Timers {
    heap: BinaryHeap<Reverse<Delayed>>,
    next_order: u64,
    #[cfg_attr(target_os = "wasi", allow(dead_code))]
    running: bool,
}

static POOL: Mutex<Pool> = Mutex::new(Pool {
    queue: VecDeque::new(),
    workers: 0,
    idle: 0,
});

static LANES: Mutex<BTreeMap<String, VecDeque<Job>>> = Mutex::new(BTreeMap::new());

static WORK: Condvar = Condvar::new();

static TIMERS: Mutex<Timers> = Mutex::new(Timers {
    heap: BinaryHeap::new(),
    next_order: 0,
    running: false,
});

static DUE: Condvar = Condvar::new();

fn locked<T>(mutex: &'static Mutex<T>) -> MutexGuard<'static, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn work() {
    let mut pool = locked(&POOL);

    loop {
        if let Some(job) = pool.queue.pop_front() {
            drop(pool);
            job.run();
            pool = locked(&POOL);
            continue;
        }

        pool.idle += 1;
        let (guard, timeout) = WORK
            .wait_timeout_while(pool, IDLE_TIMEOUT, |pool| pool.queue.is_empty())
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pool = guard;
        pool.idle -= 1;

        if timeout.timed_out() && pool.queue.is_empty() && pool.workers > IDLE_WORKERS {
            pool.workers -= 1;
            return;
        }
    }
}

pub fn spawn<T>(job: impl FnOnce() -> T + Send + 'static) {
    enqueue(Job::new(job));
}

/// Runs the jobs of one lane one after another, in the order they came; other lanes don't wait.
pub fn spawn_in_order<T>(lane: String, job: impl FnOnce() -> T + Send + 'static) {
    let job = Job::new(job);
    let mut lanes = locked(&LANES);

    match lanes.get_mut(&lane) {
        Some(waiting) => waiting.push_back(job),
        None => {
            lanes.insert(lane.clone(), VecDeque::new());
            drop(lanes);
            enqueue(job.then_next_of(lane));
        }
    }
}

fn run_next(lane: String) {
    let mut lanes = locked(&LANES);

    match lanes.get_mut(&lane).and_then(VecDeque::pop_front) {
        Some(job) => {
            drop(lanes);
            enqueue(job.then_next_of(lane));
        }
        None => {
            lanes.remove(&lane);
        }
    }
}

fn enqueue(job: Job) {
    let mut pool = locked(&POOL);
    pool.queue.push_back(job);
    let needs_worker = pool.idle < pool.queue.len() && pool.workers < MAX_WORKERS;

    if needs_worker {
        let started = crate::thread_priority::spawn(
            "astral-worker",
            crate::thread_priority::Priority::Utility,
            work,
        )
        .is_ok();

        if started {
            pool.workers += 1;
        }
    }

    drop(pool);
    WORK.notify_one();
}

#[cfg_attr(target_os = "wasi", allow(dead_code))]
fn tick() {
    let mut timers = locked(&TIMERS);

    loop {
        let now = Instant::now();

        while timers
            .heap
            .peek()
            .is_some_and(|Reverse(next)| next.due <= now)
        {
            if let Some(Reverse(due)) = timers.heap.pop() {
                enqueue(due.job);
            }
        }

        timers = match timers.heap.peek().map(|Reverse(next)| next.due) {
            Some(due) => {
                DUE.wait_timeout(timers, due.saturating_duration_since(now))
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .0
            }
            None => DUE
                .wait(timers)
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        };
    }
}

pub fn after<T>(delay: Duration, job: impl FnOnce() -> T + Send + 'static) {
    let job = Job::new(job);
    let mut timers = locked(&TIMERS);

    #[cfg(not(target_os = "wasi"))]
    if !timers.running {
        if crate::thread_priority::spawn(
            "astral-timers",
            crate::thread_priority::Priority::Utility,
            tick,
        )
        .is_err()
        {
            drop(timers);
            spawn(move || {
                std::thread::sleep(delay);
                job.run();
            });
            return;
        }

        timers.running = true;
    }

    let order = timers.next_order;
    timers.next_order += 1;
    timers.heap.push(Reverse(Delayed {
        due: Instant::now() + delay,
        order,
        job,
    }));
    drop(timers);
    DUE.notify_one();
}

/// Whether a job is waiting for a worker or running on one.
pub fn is_working() -> bool {
    let pool = locked(&POOL);

    !pool.queue.is_empty() || pool.idle < pool.workers
}

#[cfg(target_os = "wasi")]
pub fn next_due() -> Option<Instant> {
    if !locked(&POOL).queue.is_empty() {
        return Some(Instant::now());
    }

    locked(&TIMERS).heap.peek().map(|Reverse(next)| next.due)
}

#[cfg(target_os = "wasi")]
const MAX_PUMPED_JOBS: usize = 10_000;

#[cfg(target_os = "wasi")]
pub fn run_due() {
    let now = Instant::now();
    let mut due = Vec::new();

    {
        let mut timers = locked(&TIMERS);

        while timers
            .heap
            .peek()
            .is_some_and(|Reverse(next)| next.due <= now)
        {
            if let Some(Reverse(delayed)) = timers.heap.pop() {
                due.push(delayed.job);
            }
        }
    }

    locked(&POOL).queue.extend(due);

    for _ in 0..MAX_PUMPED_JOBS {
        let Some(job) = locked(&POOL).queue.pop_front() else {
            return;
        };

        job.run();
    }
}
