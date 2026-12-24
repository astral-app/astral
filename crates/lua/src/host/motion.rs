use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use super::api::Outcome;
use super::platform;
use crate::handle::Lua;
use crate::plugins::capability::Capability;

pub const MAX_PER_PLUGIN: usize = 4;
pub const DEFAULT_RATE: i64 = 30;
pub const FASTEST_RATE: i64 = 60;
const STANDARD_GRAVITY: f64 = 9.806_65;
const MS_PER_SECOND: f64 = 1000.0;
const JITTER_MS: f64 = 2.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub at_ms: f64,
    pub gravity: [f64; 3],
    pub acceleration: [f64; 3],
    pub rotation: [f64; 3],
}

impl Sample {
    pub fn from_android(
        at_ms: f64,
        gravity: [f64; 3],
        linear_acceleration: [f64; 3],
        rotation: [f64; 3],
    ) -> Self {
        let in_g = |axes: [f64; 3]| axes.map(|axis| -axis / STANDARD_GRAVITY);

        Self {
            at_ms,
            gravity: in_g(gravity),
            acceleration: in_g(linear_acceleration),
            rotation,
        }
    }

    pub fn pitch(&self) -> f64 {
        let [x, y, z] = self.gravity;

        (-y).atan2(x.hypot(z))
    }

    pub fn roll(&self) -> f64 {
        let [x, y, z] = self.gravity;

        x.atan2(y.hypot(z))
    }

    fn event(&self) -> Value {
        let axes = |[x, y, z]: [f64; 3]| json!({ "x": x, "y": y, "z": z });

        json!({
            "at": self.at_ms,
            "gravity": axes(self.gravity),
            "acceleration": axes(self.acceleration),
            "rotation": axes(self.rotation),
            "pitch": self.pitch(),
            "roll": self.roll(),
        })
    }
}

struct Listener {
    request: u64,
    plugin: String,
    rate: i64,
    due_ms: f64,
}

impl Listener {
    fn takes(&mut self, at_ms: f64) -> bool {
        let gap = MS_PER_SECOND / self.rate as f64;
        let late = at_ms - self.due_ms;

        if (-gap..-JITTER_MS).contains(&late) {
            return false;
        }

        self.due_ms = if (-JITTER_MS..gap).contains(&late) {
            self.due_ms + gap
        } else {
            at_ms + gap
        };

        true
    }
}

#[derive(Default)]
struct Sensors {
    listeners: Vec<Listener>,
    away: bool,
    running: i64,
}

static SENSORS: Mutex<Sensors> = Mutex::new(Sensors {
    listeners: Vec::new(),
    away: false,
    running: 0,
});

static DELIVERING: AtomicBool = AtomicBool::new(false);

impl Sensors {
    fn sync(&mut self) {
        let wanted = if self.away {
            0
        } else {
            self.listeners
                .iter()
                .map(|listener| listener.rate)
                .max()
                .unwrap_or_default()
        };

        if wanted != self.running {
            platform(crate::host::platform_call::Call::SetMotion { rate: wanted });
            self.running = wanted;
        }
    }
}

fn sensors() -> std::sync::MutexGuard<'static, Sensors> {
    SENSORS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn delivering() -> bool {
    DELIVERING.load(Ordering::Acquire)
}

pub fn sample(sample: Sample) {
    if DELIVERING.swap(true, Ordering::AcqRel) {
        return;
    }

    let due: Vec<u64> = sensors()
        .listeners
        .iter_mut()
        .filter_map(|listener| listener.takes(sample.at_ms).then_some(listener.request))
        .collect();

    if due.is_empty() {
        DELIVERING.store(false, Ordering::Release);
        return;
    }

    crate::support::executor::spawn(move || {
        let event = sample.event();
        let gone: Vec<u64> = due
            .into_iter()
            .filter(|request| !super::socket_event(*request, &event, false))
            .collect();

        if !gone.is_empty() {
            let mut sensors = sensors();
            sensors
                .listeners
                .retain(|listener| !gone.contains(&listener.request));
            sensors.sync();
        }

        DELIVERING.store(false, Ordering::Release);
    });
}

pub fn start(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::SensorsMotion)?;
    lua.check_type(1, crate::api::Type::Function)?;

    let rate = if lua.is_table(2) {
        lua.get_field(2, "rate");
        let rate = lua.integer(-1).unwrap_or(DEFAULT_RATE);
        lua.pop(1);
        rate
    } else {
        DEFAULT_RATE
    };

    if !(1..=FASTEST_RATE).contains(&rate) {
        return Err(format!(
            "astral.motion.start: rate is 1 to {FASTEST_RATE} readings per second"
        ));
    }

    let plugin = super::identifier_of(lua);
    let mut sensors = sensors();

    if sensors
        .listeners
        .iter()
        .filter(|listener| listener.plugin == plugin)
        .count()
        >= MAX_PER_PLUGIN
    {
        return Err(format!(
            "astral.motion.start: at most {MAX_PER_PLUGIN} listeners per plugin"
        ));
    }

    let request = super::start_callback(lua, 1);
    sensors.listeners.push(Listener {
        request,
        plugin,
        rate,
        due_ms: 0.0,
    });
    sensors.sync();
    drop(sensors);
    lua.push_integer(request as i64);

    Ok(1)
}

pub fn stop(lua: &mut Lua) -> Outcome {
    let request = u64::try_from(lua.check_integer(1)?).unwrap_or(0);
    let plugin = super::identifier_of(lua);
    let mut sensors = sensors();
    let before = sensors.listeners.len();
    sensors
        .listeners
        .retain(|listener| !(listener.request == request && listener.plugin == plugin));
    let removed = sensors.listeners.len() != before;
    sensors.sync();
    drop(sensors);

    if removed {
        super::release_callback(lua, request);
    }

    lua.push_bool(removed);

    Ok(1)
}

pub fn forget_plugin(plugin: &str) {
    let mut sensors = sensors();
    sensors
        .listeners
        .retain(|listener| listener.plugin != plugin);
    sensors.sync();
}

pub fn set_away(away: bool) {
    let mut sensors = sensors();
    sensors.away = away;
    sensors.sync();
}

#[cfg(test)]
mod tests {
    use super::{Listener, STANDARD_GRAVITY, Sample};
    use std::f64::consts::FRAC_PI_2;

    const CLOSE: f64 = 1e-9;

    fn taken(rate: i64, times_ms: impl Iterator<Item = f64>) -> usize {
        let mut listener = Listener {
            request: 1,
            plugin: "me.test".into(),
            rate,
            due_ms: 0.0,
        };

        times_ms.filter(|at_ms| listener.takes(*at_ms)).count()
    }

    #[test]
    fn a_slow_listener_gets_its_share_of_fast_readings() {
        let sixty = |index: i32| 5000.0 + f64::from(index) * 1000.0 / 60.0;

        assert_eq!(taken(60, (0..60).map(sixty)), 60);
        assert_eq!(taken(30, (0..60).map(sixty)), 30);
        assert_eq!(taken(10, (0..60).map(sixty)), 10);
    }

    #[test]
    fn a_clock_that_starts_over_does_not_silence_a_listener() {
        let times = [90_000.0, 90_100.0, 10.0, 110.0];

        assert_eq!(taken(10, times.into_iter()), 4);
    }

    #[test]
    fn androids_axes_point_the_way_ios_axes_do() {
        let flat = Sample::from_android(
            0.0,
            [0.0, 0.0, STANDARD_GRAVITY],
            [STANDARD_GRAVITY, 0.0, 0.0],
            [0.1, 0.2, 0.3],
        );

        assert!((flat.gravity[2] + 1.0).abs() < CLOSE);
        assert!((flat.acceleration[0] + 1.0).abs() < CLOSE);
        assert_eq!(flat.rotation, [0.1, 0.2, 0.3]);
        assert!(flat.pitch().abs() < CLOSE && flat.roll().abs() < CLOSE);
    }

    #[test]
    fn pitch_and_roll_follow_the_phone() {
        let held = |gravity| Sample {
            gravity,
            ..Sample::default()
        };

        assert!((held([0.0, -1.0, 0.0]).pitch() - FRAC_PI_2).abs() < CLOSE);
        assert!(held([0.0, -1.0, 0.0]).roll().abs() < CLOSE);
        assert!((held([1.0, 0.0, 0.0]).roll() - FRAC_PI_2).abs() < CLOSE);
    }
}
