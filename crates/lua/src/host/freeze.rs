use std::time::Duration;

/// A callback this long counts against the plugin; two of them pause it.
pub const SLOW_CALL: Duration = Duration::from_secs(1);
/// A callback this long pauses the plugin at once.
pub const FROZEN_CALL: Duration = Duration::from_secs(5);
pub const SLOW_CALLS_TO_PAUSE: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Fine,
    Slow,
    Pause,
}

/// Judges one callback by how long it held Discord, given how many slow callbacks the plugin already had.
pub fn verdict(slow_calls: u32, held: Duration) -> Verdict {
    if held >= FROZEN_CALL || (held >= SLOW_CALL && slow_calls + 1 >= SLOW_CALLS_TO_PAUSE) {
        return Verdict::Pause;
    }

    if held >= SLOW_CALL {
        Verdict::Slow
    } else {
        Verdict::Fine
    }
}

/// CPU time the calling thread has used; unlike wall time it stops while iOS suspends the app.
#[cfg(unix)]
pub fn thread_cpu_time() -> Option<Duration> {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let read = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut time) };

    (read == 0).then(|| {
        Duration::new(
            u64::try_from(time.tv_sec).unwrap_or(0),
            u32::try_from(time.tv_nsec).unwrap_or(0),
        )
    })
}

#[cfg(not(unix))]
pub fn thread_cpu_time() -> Option<Duration> {
    None
}

/// How long a callback held Discord: its thread's CPU time where the platform reports it, else wall time.
pub fn held(wall: Duration, cpu_before: Option<Duration>, cpu_after: Option<Duration>) -> Duration {
    match (cpu_before, cpu_after) {
        (Some(before), Some(after)) => after.saturating_sub(before).min(wall),
        _ => wall,
    }
}

/// What the plugin's failure record says when it is paused for freezing Discord.
pub fn message(stage: &str, held: Duration) -> String {
    format!(
        "paused after {stage} held Discord for {:.1} s; turn it back on in its settings once it is fixed",
        held.as_secs_f64()
    )
}
