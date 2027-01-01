//! Exceptions to an addon's settings: another value in some servers or channels, at some times of day or while the
//! phone is in some state. The one that applies stands in for the setting wherever it is read.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{PoisonError, RwLock};
use std::time::Duration;

use serde_json::{Map, Value, json};

use super::{Plugin, hooks, scopes, threads};
use crate::support::{executor, local_clock};

/// The setting that holds an addon's exceptions, by the setting they change.
pub const SETTING: &str = "@exceptions";

const TARGET: char = '@';
pub const MOST_FOR_A_SETTING: usize = 10;
const MINUTES_PER_DAY: u32 = 24 * 60;
const SECONDS_PER_MINUTE: u64 = 60;
const UNKNOWN: u8 = 0;
const LIGHT: u8 = 1;
const DARK: u8 = 2;

static ANY_APPLIES: AtomicBool = AtomicBool::new(false);
static APPLYING: RwLock<Option<HashMap<String, Applying>>> = RwLock::new(None);
static APPEARANCE: AtomicU8 = AtomicU8::new(UNKNOWN);
static AWAITED_MINUTE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, PartialEq)]
struct Applying {
    index: usize,
    value: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Light,
    Dark,
    SavingPower,
}

impl State {
    pub const ALL: [State; 3] = [State::Light, State::Dark, State::SavingPower];

    pub fn name(self) -> &'static str {
        match self {
            State::Light => "light",
            State::Dark => "dark",
            State::SavingPower => "saving_power",
        }
    }

    pub fn parse(name: &str) -> Option<State> {
        Self::ALL.into_iter().find(|state| state.name() == name)
    }
}

/// The minutes of the day an exception starts and ends at, over midnight when it ends before it starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hours {
    pub from: u32,
    pub to: u32,
}

impl Hours {
    fn read(value: &Value) -> Option<Hours> {
        let minute = |field: &str| {
            value[field]
                .as_u64()
                .and_then(|minute| u32::try_from(minute).ok())
                .filter(|minute| *minute < MINUTES_PER_DAY)
        };

        Some(Hours {
            from: minute("from")?,
            to: minute("to")?,
        })
    }

    pub fn holds(self, minute: u32) -> bool {
        if self.from <= self.to {
            (self.from..self.to).contains(&minute)
        } else {
            minute >= self.from || minute < self.to
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Exception {
    pub value: Value,
    pub guilds: Vec<String>,
    pub channels: Vec<String>,
    pub state: Option<State>,
    pub hours: Option<Hours>,
}

/// Where the user is and what the phone is doing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Situation {
    pub guild: Option<String>,
    pub channels: Vec<String>,
    pub dark: Option<bool>,
    pub saving_power: bool,
    pub minute: u32,
}

impl Exception {
    pub fn new(value: Value) -> Exception {
        Exception {
            value,
            guilds: Vec::new(),
            channels: Vec::new(),
            state: None,
            hours: None,
        }
    }

    pub fn read(value: &Value) -> Exception {
        let places = scopes::Scope::parse(value);

        Exception {
            value: value["value"].clone(),
            guilds: places.guilds,
            channels: places.channels,
            state: value["state"].as_str().and_then(State::parse),
            hours: Hours::read(value),
        }
    }

    pub fn to_json(&self) -> Value {
        let mut fields = Map::from_iter([("value".to_owned(), self.value.clone())]);

        for (name, ids) in [("guilds", &self.guilds), ("channels", &self.channels)] {
            if !ids.is_empty() {
                fields.insert(name.to_owned(), json!(ids));
            }
        }

        if let Some(state) = self.state {
            fields.insert("state".to_owned(), json!(state.name()));
        }

        if let Some(hours) = self.hours {
            fields.insert("from".to_owned(), json!(hours.from));
            fields.insert("to".to_owned(), json!(hours.to));
        }

        Value::Object(fields)
    }

    fn names_places(&self) -> bool {
        !(self.guilds.is_empty() && self.channels.is_empty())
    }

    /// How closely this fits the situation, or nothing when it does not. One without any condition never fits.
    fn fit(&self, now: &Situation) -> Option<u8> {
        let has_conditions = self.names_places() || self.state.is_some() || self.hours.is_some();
        let in_channel = self
            .channels
            .iter()
            .any(|channel| now.channels.contains(channel));
        let in_guild = now
            .guild
            .as_ref()
            .is_some_and(|guild| self.guilds.contains(guild));
        let is_there = !self.names_places() || in_channel || in_guild;
        let is_so = self.state.is_none_or(|state| match state {
            State::Light => now.dark == Some(false),
            State::Dark => now.dark == Some(true),
            State::SavingPower => now.saving_power,
        });
        let is_then = self.hours.is_none_or(|hours| hours.holds(now.minute));

        (has_conditions && is_there && is_so && is_then)
            .then_some(u8::from(in_channel) * 2 + u8::from(in_guild))
    }
}

/// The exception that applies: one for the channel before one for the server before any other, and the earlier of
/// two that fit alike.
pub fn winner(exceptions: &[Exception], now: &Situation) -> Option<usize> {
    let mut best: Option<(u8, usize)> = None;

    for (index, exception) in exceptions.iter().enumerate() {
        if let Some(fit) = exception.fit(now)
            && best.is_none_or(|(found, _)| fit > found)
        {
            best = Some((fit, index));
        }
    }

    best.map(|(_, index)| index)
}

/// The minute of the day, and the seconds since it began.
pub fn minute_of_day() -> (u32, u64) {
    let now = unsafe { libc::time(core::ptr::null_mut()) };

    local_clock::local_time(now).map_or((0, 0), |(time, _)| {
        (
            u32::try_from(time.tm_hour * 60 + time.tm_min).unwrap_or(0),
            u64::try_from(time.tm_sec).unwrap_or(0),
        )
    })
}

/// Whether the phone is in dark mode, or nothing before it said so.
pub fn dark() -> Option<bool> {
    match APPEARANCE.load(Ordering::Acquire) {
        LIGHT => Some(false),
        DARK => Some(true),
        _ => None,
    }
}

fn situation() -> Situation {
    let open = crate::wire::ids::current_channel();
    let open = (open != 0).then(|| open.to_string());

    Situation {
        guild: open.as_deref().and_then(hooks::guild_of),
        channels: open
            .iter()
            .cloned()
            .chain(open.as_deref().and_then(threads::parent_of))
            .collect(),
        dark: dark(),
        saving_power: crate::wire::loops::saving(),
        minute: minute_of_day().0,
    }
}

fn stored_key(identifier: &str, key: &str) -> String {
    format!("{identifier}.setting.{SETTING}.{key}")
}

fn setting_key(identifier: &str, key: &str) -> String {
    format!("{identifier}.setting.{key}")
}

fn read_list(value: &Value) -> Vec<Exception> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .take(MOST_FOR_A_SETTING)
        .map(Exception::read)
        .collect()
}

pub fn of(identifier: &str, key: &str) -> Vec<Exception> {
    super::stored(&stored_key(identifier, key))
        .map(|value| read_list(&value))
        .unwrap_or_default()
}

fn save(identifier: &str, key: &str, exceptions: &[Exception]) {
    let stored = stored_key(identifier, key);

    if exceptions.is_empty() {
        super::forget_stored(&stored);
    } else {
        super::store(&stored, exceptions.iter().map(Exception::to_json).collect());
    }

    look_again();
}

fn stored_exceptions(plugin: *mut Plugin) -> Option<(String, Map<String, Value>)> {
    let identifier = unsafe { &*plugin }.identifier().to_owned();

    match super::stored(&setting_key(&identifier, SETTING)) {
        Some(Value::Object(stored)) if !stored.is_empty() => Some((identifier, stored)),
        _ => None,
    }
}

fn applying_now(hours: &mut Vec<Hours>) -> HashMap<String, Applying> {
    let now = situation();
    let mut found = HashMap::new();

    for (identifier, stored) in super::plugins().into_iter().filter_map(stored_exceptions) {
        for (key, list) in &stored {
            let exceptions = read_list(list);
            hours.extend(exceptions.iter().filter_map(|exception| exception.hours));

            if let Some(index) = winner(&exceptions, &now) {
                let value = exceptions[index].value.clone();
                found.insert(setting_key(&identifier, key), Applying { index, value });
            }
        }
    }

    found
}

fn read_applying<T>(key: &str, read: impl FnOnce(&Applying) -> T) -> Option<T> {
    if !ANY_APPLIES.load(Ordering::Acquire) {
        return None;
    }

    APPLYING
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()?
        .get(key)
        .map(read)
}

/// The value an exception gives the setting stored under `key` right now.
pub fn value(key: &str) -> Option<Value> {
    read_applying(key, |applying| applying.value.clone())
}

/// Which exception applies to a setting right now.
pub fn applying(identifier: &str, key: &str) -> Option<usize> {
    read_applying(&setting_key(identifier, key), |applying| applying.index)
}

/// The minutes from a minute of the day until any of the hours start or end.
pub fn minutes_to_edge(hours: &[Hours], minute: u32) -> Option<u32> {
    hours
        .iter()
        .flat_map(|hours| [hours.from, hours.to])
        .map(
            |edge| match (edge + MINUTES_PER_DAY - minute) % MINUTES_PER_DAY {
                0 => MINUTES_PER_DAY,
                minutes => minutes,
            },
        )
        .min()
}

/// How long it is until any of the hours start or end.
pub fn time_to_edge(hours: &[Hours]) -> Option<Duration> {
    let (minute, second) = minute_of_day();
    let seconds = u64::from(minutes_to_edge(hours, minute)?) * SECONDS_PER_MINUTE;

    Some(Duration::from_secs(seconds - second.min(59)))
}

fn await_next(hours: &[Hours]) {
    let awaited = AWAITED_MINUTE.fetch_add(1, Ordering::AcqRel) + 1;

    let Some(delay) = time_to_edge(hours) else {
        return;
    };

    executor::after(delay, move || {
        if AWAITED_MINUTE.load(Ordering::Acquire) == awaited {
            look_again();
        }
    });
}

/// Finds out which exceptions apply now, and tells every plugin whose settings read differently since the last look.
pub fn look_again() {
    let _held = super::lock();
    let mut hours = Vec::new();
    let found = applying_now(&mut hours);
    ANY_APPLIES.store(!found.is_empty(), Ordering::Release);
    let before = APPLYING
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .replace(found.clone())
        .unwrap_or_default();
    await_next(&hours);

    let value_in = |all: &HashMap<String, Applying>, key: &str| {
        all.get(key).map(|applying| applying.value.clone())
    };

    let mut changed: Vec<&String> = before.keys().chain(found.keys()).collect();
    changed.sort_unstable();
    changed.dedup();
    changed.retain(|key| value_in(&before, key) != value_in(&found, key));

    for key in changed {
        if let Some((identifier, name)) = key.split_once(".setting.") {
            super::ui::setting_reads_differently(identifier, name);
        }
    }
}

fn exist() -> bool {
    let _held = super::lock();

    super::plugins()
        .into_iter()
        .any(|plugin| stored_exceptions(plugin).is_some())
}

/// Looks again after the channel, the phone's state or the stored settings changed.
pub fn situation_changed() {
    executor::spawn_in_order(SETTING.to_owned(), || {
        if ANY_APPLIES.load(Ordering::Acquire) || exist() {
            look_again();
        }
    });
}

/// Keeps whether the phone is in dark mode. Whether that is news.
pub fn appearance_changed(dark: bool) -> bool {
    let shown = if dark { DARK } else { LIGHT };
    let changed = APPEARANCE.swap(shown, Ordering::AcqRel) != shown;

    if changed {
        situation_changed();
    }

    changed
}

/// Where an exception is kept: which one it is, and the setting it changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target<'a> {
    pub index: usize,
    pub key: &'a str,
}

/// The name the settings pages use for one exception of a setting.
pub fn target_name(index: usize, key: &str) -> String {
    format!("{TARGET}{index}{TARGET}{key}")
}

pub fn target(name: &str) -> Option<Target<'_>> {
    let (index, key) = name.strip_prefix(TARGET)?.split_once(TARGET)?;

    Some(Target {
        index: index.parse().ok()?,
        key,
    })
}

/// The setting a name from the settings pages is about, whether it names the setting itself or an exception to it.
pub fn setting_of(name: &str) -> &str {
    target(name).map_or(name, |target| target.key)
}

/// The exceptions of a setting the way the settings pages list a setting, each under its own name and with its own
/// value. Notes on the setting itself which of them applies.
pub fn listed(identifier: &str, entry: &mut Value) -> Vec<Value> {
    let key = entry["key"].as_str().unwrap_or_default().to_owned();
    let exceptions = of(identifier, &key);

    if let Some(index) = applying(identifier, &key) {
        entry["applying"] = json!(target_name(index, &key));
    }

    exceptions
        .into_iter()
        .enumerate()
        .map(|(index, exception)| {
            let mut listed = entry.clone();
            listed["key"] = json!(target_name(index, &key));

            if exception.value.is_boolean() {
                listed["on"] = exception.value.clone();
            } else {
                listed["value"] = exception.value.clone();
            }

            listed["conditions"] = exception.to_json();
            listed
        })
        .collect()
}

pub fn add(identifier: &str, key: &str, value: Value) -> Option<usize> {
    let _held = super::lock();
    let mut exceptions = of(identifier, key);

    if exceptions.len() >= MOST_FOR_A_SETTING {
        return None;
    }

    exceptions.push(Exception::new(value));
    save(identifier, key, &exceptions);

    Some(exceptions.len() - 1)
}

pub fn change(identifier: &str, target: Target<'_>, change: impl FnOnce(&mut Exception)) {
    let _held = super::lock();
    let mut exceptions = of(identifier, target.key);

    if let Some(exception) = exceptions.get_mut(target.index) {
        change(exception);
        save(identifier, target.key, &exceptions);
    }
}

pub fn remove(identifier: &str, target: Target<'_>) {
    let _held = super::lock();
    let mut exceptions = of(identifier, target.key);

    if target.index < exceptions.len() {
        exceptions.remove(target.index);
        save(identifier, target.key, &exceptions);
    }
}

/// Stores a value a settings page chose for an exception. Whether the name was an exception's.
pub fn set_value(identifier: &str, name: &str, value: Value) -> bool {
    let Some(target) = target(name) else {
        return false;
    };

    change(identifier, target, |exception| exception.value = value);

    true
}

pub fn forget(identifier: &str) {
    super::forget_stored(&setting_key(identifier, SETTING));
    look_again();
}
