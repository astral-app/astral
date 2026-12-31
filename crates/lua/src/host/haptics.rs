use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::handle::Lua;
use crate::host::api::Outcome;
use crate::host::{Platform, platform, platform_call::Call};
use crate::plugins::capability::Capability;

pub const MAX_EVENTS: usize = 64;
pub const MAX_LENGTH_MS: f64 = 10_000.0;
pub const MAX_DURATION_MS: f64 = 5_000.0;
const DEFAULT_INTENSITY: f64 = 1.0;
const DEFAULT_SHARPNESS: f64 = 0.5;
const TRANSIENT_PULSE_MS: f64 = 20.0;
const FULL_AMPLITUDE: f64 = 255.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HapticEvent {
    pub time: f64,
    pub intensity: f64,
    pub sharpness: f64,
    pub duration: f64,
}

impl HapticEvent {
    pub fn continuous(&self) -> bool {
        self.duration > 0.0
    }
}

pub fn normalized(raw: &[HapticEvent]) -> Result<Vec<HapticEvent>, String> {
    if raw.is_empty() || raw.len() > MAX_EVENTS {
        return Err(format!("give between 1 and {MAX_EVENTS} events"));
    }

    let mut events = Vec::with_capacity(raw.len());

    for event in raw {
        let finite = [event.time, event.intensity, event.sharpness, event.duration]
            .iter()
            .all(|value| value.is_finite());

        if !finite || event.time < 0.0 || event.duration < 0.0 {
            return Err("times and durations are milliseconds from 0".into());
        }

        if event.duration > MAX_DURATION_MS || event.time + event.duration > MAX_LENGTH_MS {
            return Err(format!(
                "a pattern lasts at most {MAX_LENGTH_MS} ms and an event at most {MAX_DURATION_MS} ms"
            ));
        }

        events.push(HapticEvent {
            time: event.time,
            intensity: event.intensity.clamp(0.0, 1.0),
            sharpness: event.sharpness.clamp(0.0, 1.0),
            duration: event.duration,
        });
    }

    events.sort_by(|left, right| left.time.total_cmp(&right.time));

    Ok(events)
}

fn parameters(event: &HapticEvent) -> Value {
    json!([
        { "ParameterID": "HapticIntensity", "ParameterValue": event.intensity },
        { "ParameterID": "HapticSharpness", "ParameterValue": event.sharpness },
    ])
}

pub fn core_haptics_pattern(events: &[HapticEvent]) -> Value {
    let entries: Vec<Value> = events
        .iter()
        .map(|event| {
            let mut body = json!({
                "Time": event.time / 1000.0,
                "EventType": if event.continuous() { "HapticContinuous" } else { "HapticTransient" },
                "EventParameters": parameters(event),
            });

            if event.continuous() {
                body["EventDuration"] = json!(event.duration / 1000.0);
            }

            json!({ "Event": body })
        })
        .collect();

    json!({ "Pattern": entries })
}

/// How long these events are felt, from the start of the pattern.
pub fn length_ms(events: &[HapticEvent]) -> f64 {
    events
        .iter()
        .map(|event| event.time + event.duration.max(TRANSIENT_PULSE_MS))
        .fold(0.0, f64::max)
}

/// A phone setting astral switches on for as long as patterns play, and then puts back.
#[derive(Default)]
pub struct BorrowedSetting {
    until_ms: Option<f64>,
}

impl BorrowedSetting {
    pub const fn new() -> Self {
        Self { until_ms: None }
    }

    /// Whether to switch the setting on for a pattern. One that was on already is left alone.
    pub fn borrow(&mut self, now_ms: f64, length_ms: f64, is_on: bool) -> bool {
        if self.until_ms.is_none() && is_on {
            return false;
        }

        let until = now_ms + length_ms;
        self.until_ms = Some(self.until_ms.map_or(until, |earlier| earlier.max(until)));

        !is_on
    }

    /// Whether the last pattern is over and the setting goes back.
    pub fn give_back(&mut self, now_ms: f64) -> bool {
        self.until_ms
            .take_if(|until_ms| now_ms >= *until_ms)
            .is_some()
    }
}

struct Pulse {
    start: i64,
    end: i64,
    amplitude: i32,
}

fn pulse(event: &HapticEvent) -> Pulse {
    let length = if event.continuous() {
        event.duration
    } else {
        TRANSIENT_PULSE_MS
    };

    Pulse {
        start: event.time.round() as i64,
        end: (event.time + length).round() as i64,
        amplitude: (event.intensity * FULL_AMPLITUDE).round().max(1.0) as i32,
    }
}

fn strongest(pulses: &[Pulse], moment: i64) -> i32 {
    pulses
        .iter()
        .filter(|pulse| (pulse.start..pulse.end).contains(&moment))
        .map(|pulse| pulse.amplitude)
        .max()
        .unwrap_or(0)
}

pub fn waveform(events: &[HapticEvent]) -> (Vec<i64>, Vec<i32>) {
    let pulses: Vec<Pulse> = events.iter().map(pulse).collect();
    let mut moments: Vec<i64> = pulses
        .iter()
        .flat_map(|pulse| [pulse.start, pulse.end])
        .chain([0])
        .collect();
    moments.sort_unstable();
    moments.dedup();
    let mut timings: Vec<i64> = Vec::with_capacity(moments.len());
    let mut amplitudes: Vec<i32> = Vec::with_capacity(moments.len());

    for (start, end) in moments.iter().zip(moments.iter().skip(1)) {
        let amplitude = strongest(&pulses, *start);

        if amplitudes.last() == Some(&amplitude)
            && let Some(timing) = timings.last_mut()
        {
            *timing += end - start;
            continue;
        }

        timings.push(end - start);
        amplitudes.push(amplitude);
    }

    (timings, amplitudes)
}

fn field(lua: &mut Lua, name: &str, fallback: f64) -> f64 {
    lua.get_field(-1, name);

    let value = if lua.is_number(-1) {
        lua.to_number(-1)
    } else {
        fallback
    };

    lua.pop(1);

    value
}

/// Reads the list of events at `index`, as an addon wrote it.
pub(super) fn read_events(lua: &mut Lua, index: i32) -> Result<Vec<HapticEvent>, String> {
    let count = usize::try_from(lua.len(index)).unwrap_or_default();

    if count == 0 || count > MAX_EVENTS {
        return Err(format!("give between 1 and {MAX_EVENTS} events"));
    }

    let mut events = Vec::with_capacity(count);

    for position in 1..=count {
        lua.raw_get_index(index, position as crate::api::Integer);

        if !lua.is_table(-1) {
            lua.pop(1);
            return Err(format!("event {position} is not a table"));
        }

        events.push(HapticEvent {
            time: field(lua, "time", 0.0),
            intensity: field(lua, "intensity", DEFAULT_INTENSITY),
            sharpness: field(lua, "sharpness", DEFAULT_SHARPNESS),
            duration: field(lua, "duration", 0.0),
        });
        lua.pop(1);
    }

    normalized(&events)
}

pub fn pattern(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiHaptics)?;
    lua.check_type(1, crate::api::Type::Table)?;
    let events =
        read_events(lua, 1).map_err(|problem| format!("astral.haptics.pattern: {problem}"))?;
    let encoded = serde_json::to_string(&events).unwrap_or_default();

    match platform(Call::PlayHaptics { events: &encoded }) {
        Platform::Missing => {
            Err("astral.haptics.pattern: haptics are unavailable on this build".into())
        }
        reply => {
            lua.push_bool(matches!(reply, Platform::Value(Value::Bool(true))));
            Ok(1)
        }
    }
}
