use std::collections::BTreeMap;
#[cfg(not(target_os = "wasi"))]
use std::sync::Once;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::handle::Lua;
use crate::host;

struct Queue {
    due: BTreeMap<(Instant, u64), u64>,
    sequence: u64,
}

static QUEUE: Mutex<Queue> = Mutex::new(Queue {
    due: BTreeMap::new(),
    sequence: 0,
});

static WAKE: Condvar = Condvar::new();
#[cfg(not(target_os = "wasi"))]
static THREAD: Once = Once::new();

fn queue() -> std::sync::MutexGuard<'static, Queue> {
    QUEUE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg_attr(target_os = "wasi", allow(dead_code))]
fn take_due(guard: &mut Queue, now: Instant) -> Vec<u64> {
    let mut due = Vec::new();

    while let Some((&key, &identifier)) = guard.due.iter().next() {
        if key.0 > now {
            break;
        }

        guard.due.remove(&key);
        due.push(identifier);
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

    for identifier in due {
        fire(identifier);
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

        for identifier in due {
            fire(identifier);
        }

        guard = queue();
    }
}

pub fn schedule(identifier: u64, delay: i64) {
    #[cfg(not(target_os = "wasi"))]
    THREAD.call_once(|| {
        std::thread::spawn(run);
    });
    let mut guard = queue();
    guard.sequence += 1;
    let sequence = guard.sequence;
    guard.due.insert(
        (
            Instant::now() + Duration::from_millis(delay.max(0) as u64),
            sequence,
        ),
        identifier,
    );
    WAKE.notify_one();
}

pub(crate) fn fire(identifier: u64) {
    let _held = host::lock();

    for plugin in host::plugins() {
        let Some(timer) = (unsafe { &*plugin }).timers.get(&identifier).copied() else {
            continue;
        };

        if timer.interval == 0 {
            unsafe { (*plugin).timers.remove(&identifier) };
        }

        if !unsafe { (*plugin).running() } {
            return;
        }

        let mut lua = unsafe { Lua::from_raw((*plugin).state()) };
        let top = lua.top();
        lua.push_reference(timer.reference);

        if timer.interval == 0 {
            lua.release(timer.reference);
        }

        if !host::call(plugin, 0, 0, "timer") {
            lua.set_top(top);
            host::fail_and_stop(plugin);
            return;
        }

        lua.set_top(top);

        if timer.interval != 0 && unsafe { (*plugin).timers.contains_key(&identifier) } {
            schedule(identifier, timer.interval);
        }

        return;
    }
}
