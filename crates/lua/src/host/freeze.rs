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

/// What the plugin's failure record says when it is paused for freezing Discord.
pub fn message(stage: &str, held: Duration) -> String {
    format!(
        "paused after {stage} held Discord for {:.1} s; turn it back on in its settings once it is fixed",
        held.as_secs_f64()
    )
}
