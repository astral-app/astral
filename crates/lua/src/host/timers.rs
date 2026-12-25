use std::collections::BTreeMap;
#[cfg(not(target_os = "wasi"))]
use std::sync::Once;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::handle::Lua;
use crate::host;

/// A timer and the addon that set it; the address is only compared until the addon is known to run.
#[derive(Clone, Copy)]
struct Due {
    timer: u64,
    owner: usize,
}

struct Queue {
    due: BTreeMap<(Instant, u64), Due>,
    sequence: u64,
}

static QUEUE: Mutex<Queue> = Mutex::new(Queue {
    due: BTreeMap::new(),
    sequence: 0,
});

static WAKE: Condvar = Condvar::new();
static EPOCH: OnceLock<Instant> = OnceLock::new();
static LAST_ACTIVITY: AtomicU64 = AtomicU64::new(0);

pub const IDLE_QUIET_MS: i64 = 250;
const COALESCE_GRIDS: [(i64, u64); 2] = [(10_000, 1_000), (1_000, 100)];
pub const IDLE_STAGE: &str = "idle";

fn epoch() -> Instant {
    *EPOCH.get_or_init(Instant::now)
}

pub fn note_activity(at: Instant) {
    let elapsed = at.saturating_duration_since(epoch()).as_millis() as u64;
    LAST_ACTIVITY.fetch_max(elapsed, Ordering::Relaxed);
}

fn quiet_remaining(now: Instant) -> i64 {
    let elapsed = now.saturating_duration_since(epoch()).as_millis() as i64;
    let last = LAST_ACTIVITY.load(Ordering::Relaxed) as i64;

    (last + IDLE_QUIET_MS - elapsed).max(0)
}

fn postponed(timer: &host::Timer, now: Instant) -> Option<i64> {
    let deadline = timer.idle_deadline?;
    let remaining = quiet_remaining(now);

    (remaining > 0 && now < deadline)
        .then(|| remaining.min(deadline.saturating_duration_since(now).as_millis() as i64))
}
#[cfg(not(target_os = "wasi"))]
static THREAD: Once = Once::new();

fn queue() -> std::sync::MutexGuard<'static, Queue> {
    QUEUE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg_attr(target_os = "wasi", allow(dead_code))]
fn take_due(guard: &mut Queue, now: Instant) -> Vec<Due> {
    let mut due = Vec::new();

    while let Some((&key, &timer)) = guard.due.iter().next() {
        if key.0 > now {
            break;
        }

        guard.due.remove(&key);
        due.push(timer);
    }

    due
}

#[cfg(target_os = "wasi")]
pub fn next_due() -> Option<Instant> {
    queue().due.keys().next().map(|(due, _)| *due)
}

#[cfg(target_os = "wasi")]
pub fn fire_due() {
    let due = take_due(&mut queue(), Instant::now());

    for timer in due {
        fire_due_timer(timer);
    }
}

#[cfg_attr(target_os = "wasi", allow(dead_code))]
fn run() {
    let mut guard = queue();

    loop {
        let Some((&(next, _), _)) = guard.due.iter().next() else {
            guard = WAKE
                .wait(guard)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            continue;
        };

        let now = Instant::now();

        if now < next {
            guard = WAKE
                .wait_timeout(guard, next - now)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .0;
            continue;
        }

        let due = take_due(&mut guard, now);
        drop(guard);

        for timer in due {
            fire_due_timer(timer);
        }

        guard = queue();
    }
}

fn grid_for(delay: i64) -> Option<u64> {
    COALESCE_GRIDS
        .iter()
        .find(|(from, _)| delay >= *from)
        .map(|(_, grid)| *grid)
}

pub fn coalesced_due(now: Instant, delay: i64) -> Instant {
    let exact = now + Duration::from_millis(delay.max(0) as u64);
    let Some(grid) = grid_for(delay) else {
        return exact;
    };
    let since_epoch = exact.saturating_duration_since(epoch()).as_millis() as u64;
    let snapped = since_epoch.div_ceil(grid) * grid;

    epoch() + Duration::from_millis(snapped)
}

pub fn schedule(plugin: *mut host::Plugin, timer: u64, delay: i64) {
    #[cfg(not(target_os = "wasi"))]
    THREAD.call_once(|| {
        std::thread::spawn(|| {
            astral_base::thread_priority::lower_current(
                astral_base::thread_priority::Priority::Utility,
            );
            run();
        });
    });
    let mut guard = queue();
    guard.sequence += 1;
    let sequence = guard.sequence;
    guard.due.insert(
        (coalesced_due(Instant::now(), delay), sequence),
        Due {
            timer,
            owner: plugin.addr(),
        },
    );
    WAKE.notify_one();
}

fn holds(plugin: *mut host::Plugin, timer: u64) -> bool {
    unsafe { &*plugin }.timers.contains_key(&timer)
}

fn fire_due_timer(due: Due) {
    let _held = host::lock();

    if let Some(plugin) = host::running_at(due.owner).filter(|plugin| holds(*plugin, due.timer)) {
        fire_timer(plugin, due.timer);
    }
}

/// Runs a timer known only by its number, as the studio does.
pub(crate) fn fire(identifier: u64) {
    let _held = host::lock();

    if let Some(plugin) = host::plugins()
        .into_iter()
        .find(|plugin| holds(*plugin, identifier))
    {
        fire_timer(plugin, identifier);
    }
}

fn fire_timer(plugin: *mut host::Plugin, identifier: u64) {
    let Some(timer) = (unsafe { &*plugin }).timers.get(&identifier).cloned() else {
        return;
    };

    if let Some(wait) = postponed(&timer, Instant::now()) {
        schedule(plugin, identifier, wait.max(1));
        return;
    }

    if timer.interval == 0 {
        unsafe { (*plugin).timers.remove(&identifier) };
    }

    if !unsafe { (*plugin).running() } {
        return;
    }

    let mut lua = unsafe { Lua::from_raw((*plugin).state()) };
    let top = lua.top();
    lua.push_reference(timer.callback.reference);

    if timer.interval == 0 {
        lua.release(timer.callback.reference);
    }

    let stage = if timer.idle_deadline.is_some() {
        IDLE_STAGE
    } else {
        "timer"
    };

    if !host::call_started(plugin, timer.callback.started.as_ref(), 0, 0, stage) {
        lua.set_top(top);
        host::callback_failed(plugin);
        return;
    }

    lua.set_top(top);

    if timer.interval != 0 && unsafe { (*plugin).timers.contains_key(&identifier) } {
        schedule(plugin, identifier, timer.interval);
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{IDLE_QUIET_MS, coalesced_due, epoch, note_activity, postponed};
    use crate::host::{Callback, Timer};

    fn idle_timer(deadline: Instant) -> Timer {
        Timer {
            callback: Callback {
                reference: 0,
                started: None,
            },
            interval: 0,
            delay: IDLE_QUIET_MS,
            idle_deadline: Some(deadline),
        }
    }

    #[test]
    fn idle_waits_for_quiet_until_its_deadline() {
        let now = Instant::now() + Duration::from_secs(60);
        note_activity(now);

        let waiting = postponed(&idle_timer(now + Duration::from_secs(5)), now);
        assert!(waiting.is_some_and(|wait| wait > 0 && wait <= IDLE_QUIET_MS));

        assert_eq!(postponed(&idle_timer(now), now), None);

        let quiet = now + Duration::from_millis(IDLE_QUIET_MS as u64 + 1);
        assert_eq!(
            postponed(&idle_timer(quiet + Duration::from_secs(5)), quiet),
            None
        );
    }

    #[test]
    fn long_timers_share_wakeups_and_short_ones_stay_exact() {
        let now = epoch() + Duration::from_millis(1_234);

        assert_eq!(coalesced_due(now, 50), now + Duration::from_millis(50));
        assert_eq!(
            coalesced_due(now, 1_000),
            epoch() + Duration::from_millis(2_300)
        );
        assert_eq!(
            coalesced_due(now, 10_000),
            coalesced_due(now + Duration::from_millis(500), 10_000)
        );
        assert!(coalesced_due(now, 10_000) >= now + Duration::from_millis(10_000));
    }
}
