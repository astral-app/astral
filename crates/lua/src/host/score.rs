use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::api::{Outcome, asked_volume, directory, field_text, own_sound, plugin_sound_path};
use super::haptics::{self, HapticEvent};
use super::ui::{animate_spring, animate_targets, node_at};
use super::{notes, sound_volume};
use crate::api::{Integer, Type};
use crate::handle::Lua;
use crate::host::platform_call::Call;
use crate::host::{Platform, platform};
use crate::plugins::capability::Capability;
use crate::support::playing::Sound;
use crate::wire::children::node_record;
use crate::wire::springs::{self, Channel, Level, Spring};

pub const MAX_CUES: usize = 64;
pub const MAX_SOUNDS: usize = 8;
pub const MAX_LENGTH_MS: f64 = 10_000.0;

/// How many scores a phone plays at once; the oldest ends when there are more.
pub const MOST_SCORES: usize = 4;

const LONGEST_DELAY_MS: f64 = 500.0;

const CUE_KEYS: [&str; 13] = [
    "time",
    "sound",
    "notes",
    "volume",
    "voice",
    "length",
    "brightness",
    "echo",
    "haptics",
    "node",
    "to",
    "from",
    "spring",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CuedSound {
    pub time: f64,
    pub volume: f64,
    pub path: String,
}

/// Everything an addon wants to happen together, checked and ready to start. Times are milliseconds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Score {
    pub owner: String,
    pub id: u64,
    pub sounds: Vec<CuedSound>,
    pub vibration: Vec<HapticEvent>,
    /// When each picture change is due; the changes themselves stay in the core.
    pub pictures: Vec<f64>,
}

/// How long after a phone starts something a person notices it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OutputDelay {
    pub sound_ms: f64,
    pub vibration_ms: f64,
    pub picture_ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Sound(usize),
    Vibration,
    Picture(usize),
}

/// Something to start, `at_ms` after the shared start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub at_ms: f64,
    pub part: Part,
}

impl OutputDelay {
    fn of(&self, part: Part) -> f64 {
        let delay = match part {
            Part::Sound(_) => self.sound_ms,
            Part::Vibration => self.vibration_ms,
            Part::Picture(_) => self.picture_ms,
        };

        if delay.is_finite() {
            delay.clamp(0.0, LONGEST_DELAY_MS)
        } else {
            0.0
        }
    }
}

impl Score {
    pub fn sound(&self) -> Sound {
        Sound {
            owner: self.owner.clone(),
            id: self.id,
        }
    }

    fn parts(&self) -> Vec<(f64, Part)> {
        let sounds = self
            .sounds
            .iter()
            .enumerate()
            .map(|(position, sound)| (sound.time, Part::Sound(position)));
        let vibration = (!self.vibration.is_empty()).then_some((0.0, Part::Vibration));
        let pictures = self
            .pictures
            .iter()
            .enumerate()
            .map(|(position, time)| (*time, Part::Picture(position)));

        sounds.chain(vibration).chain(pictures).collect()
    }

    /// When to start each part so that all are noticed at their time, none sooner than `ready_ms`.
    pub fn plan(&self, delay: &OutputDelay, ready_ms: f64) -> Vec<Step> {
        let parts = self.parts();
        let lead = parts
            .iter()
            .map(|(time, part)| delay.of(*part) - time)
            .fold(0.0, f64::max);
        let mut steps: Vec<Step> = parts
            .into_iter()
            .map(|(time, part)| Step {
                at_ms: ready_ms + lead + time - delay.of(part),
                part,
            })
            .collect();
        steps.sort_by(|left, right| left.at_ms.total_cmp(&right.at_ms));

        steps
    }
}

/// The delay of a sound that was started `elapsed_ms` ago and is heard at `position_ms` now.
pub fn heard_delay(elapsed_ms: f64, position_ms: f64) -> Option<f64> {
    (position_ms > 0.0).then(|| (elapsed_ms - position_ms).clamp(0.0, LONGEST_DELAY_MS))
}

struct Picture {
    time: f64,
    node: i32,
    from: Vec<(Channel, Level)>,
    to: Vec<(Channel, Level)>,
    spring: Spring,
}

struct Pictures {
    owner: String,
    waiting: BTreeMap<usize, Picture>,
}

static PICTURES: Mutex<BTreeMap<u64, Pictures>> = Mutex::new(BTreeMap::new());

fn pictures() -> MutexGuard<'static, BTreeMap<u64, Pictures>> {
    PICTURES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts a picture change of a score that still runs, and tells whether anything moves.
pub fn show(score: u64, position: usize) -> bool {
    let picture = {
        let mut scores = pictures();

        let Some(running) = scores.get_mut(&score) else {
            return false;
        };

        let picture = running.waiting.remove(&position);

        if running.waiting.is_empty() {
            scores.remove(&score);
        }

        picture
    };

    picture.is_some_and(|picture| {
        node_record(picture.node).is_some()
            && springs::animate_from(picture.node, &picture.from, &picture.to, picture.spring)
                .is_ok()
    })
}

/// Drops the picture changes of a score the phone no longer plays.
pub fn ended(score: u64) {
    pictures().remove(&score);
}

pub fn forget(owner: &str, id: Option<u64>) {
    pictures().retain(|known, running| {
        running.owner != owner || id.is_some_and(|wanted| wanted != *known)
    });
}

#[derive(Default)]
struct Draft {
    sounds: Vec<CuedSound>,
    vibration: Vec<HapticEvent>,
    pictures: Vec<Picture>,
}

fn has(lua: &mut Lua, index: i32, key: &str) -> bool {
    lua.get_field(index, key);
    let given = !lua.is_none_or_nil(-1);
    lua.pop(1);

    given
}

fn with_field<T>(lua: &mut Lua, index: i32, key: &str, read: impl FnOnce(&mut Lua, i32) -> T) -> T {
    lua.get_field(index, key);
    let top = lua.top();
    let value = read(lua, top);
    lua.set_top(top - 1);

    value
}

fn table_field<T>(
    lua: &mut Lua,
    index: i32,
    key: &str,
    read: impl FnOnce(&mut Lua, i32) -> Result<T, String>,
) -> Result<T, String> {
    with_field(lua, index, key, |lua, field| {
        if lua.is_table(field) {
            read(lua, field)
        } else {
            Err(format!("{key} is not a table"))
        }
    })
}

fn check_keys(lua: &mut Lua, cue: i32) -> Result<(), String> {
    lua.push_nil();

    while lua.next(cue) {
        lua.pop(1);
        let name = lua.display(-1);

        if !CUE_KEYS.contains(&name.as_str()) {
            lua.pop(1);
            return Err(format!("{name} is not part of a cue"));
        }
    }

    Ok(())
}

fn read_time(lua: &mut Lua, cue: i32) -> Result<f64, String> {
    with_field(lua, cue, "time", |lua, field| {
        if lua.is_none_or_nil(field) {
            return Ok(0.0);
        }

        let time = lua.to_number(field);

        if lua.is_number(field) && (0.0..=MAX_LENGTH_MS).contains(&time) {
            Ok(time)
        } else {
            Err(format!("time is 0 to {MAX_LENGTH_MS} milliseconds"))
        }
    })
}

fn read_sound(lua: &mut Lua, cue: i32, time: f64) -> Result<Option<CuedSound>, String> {
    let (has_file, has_notes) = (has(lua, cue, "sound"), has(lua, cue, "notes"));

    if !has_file && !has_notes {
        return Ok(None);
    }

    if has_file && has_notes {
        return Err("give sound or notes, not both".to_owned());
    }

    lua.require_permission(Capability::Audio)?;
    let volume = asked_volume(lua, cue)?;

    let path = if has_file {
        let file = field_text(lua, cue, "sound").ok_or("sound is the name of a file")?;
        plugin_sound_path(&directory(lua), &file).ok_or_else(|| {
            format!("{file} is not an mp3, m4a, wav, caf or aac file in the plugin")
        })?
    } else {
        let phrase = table_field(lua, cue, "notes", |lua, notes| {
            notes::read_phrase(lua, notes, cue)
        })?;

        notes::file(&phrase)?.to_string_lossy().into_owned()
    };

    Ok(Some(CuedSound { time, volume, path }))
}

fn read_vibration(lua: &mut Lua, cue: i32, time: f64) -> Result<Vec<HapticEvent>, String> {
    if !has(lua, cue, "haptics") {
        return Ok(Vec::new());
    }

    lua.require_permission(Capability::UiHaptics)?;
    let events = table_field(lua, cue, "haptics", haptics::read_events)
        .map_err(|problem| format!("haptics: {problem}"))?;

    Ok(events
        .into_iter()
        .map(|event| HapticEvent {
            time: event.time + time,
            ..event
        })
        .collect())
}

fn read_picture(lua: &mut Lua, cue: i32, time: f64) -> Result<Option<Picture>, String> {
    if !has(lua, cue, "node") {
        return if has(lua, cue, "to") {
            Err("to needs a node".to_owned())
        } else {
            Ok(None)
        };
    }

    lua.require_permission(Capability::UiPatch)?;
    let node = with_field(lua, cue, "node", node_at)?;
    let to = table_field(lua, cue, "to", animate_targets)?;

    if to.is_empty() {
        return Err("to has no properties to animate".to_owned());
    }

    let from = if has(lua, cue, "from") {
        table_field(lua, cue, "from", animate_targets)?
    } else {
        Vec::new()
    };

    let spring = with_field(lua, cue, "spring", animate_spring);

    Ok(Some(Picture {
        time,
        node,
        from,
        to,
        spring,
    }))
}

impl Draft {
    fn add_cue(&mut self, lua: &mut Lua, cue: i32) -> Result<(), String> {
        if !lua.is_table(cue) {
            return Err("it is not a table".to_owned());
        }

        check_keys(lua, cue)?;
        let time = read_time(lua, cue)?;
        let sound = read_sound(lua, cue, time)?;
        let vibration = read_vibration(lua, cue, time)?;
        let picture = read_picture(lua, cue, time)?;

        if sound.is_none() && vibration.is_empty() && picture.is_none() {
            return Err("it needs a sound, notes, haptics or a node".to_owned());
        }

        self.sounds.extend(sound);
        self.vibration.extend(vibration);
        self.pictures.extend(picture);

        Ok(())
    }

    fn checked(mut self) -> Result<Draft, String> {
        if self.sounds.len() > MAX_SOUNDS {
            return Err(format!("a score plays at most {MAX_SOUNDS} sounds"));
        }

        if !self.vibration.is_empty() {
            self.vibration = haptics::normalized(&self.vibration)
                .map_err(|problem| format!("all haptics together: {problem}"))?;
        }

        self.sounds
            .sort_by(|left, right| left.time.total_cmp(&right.time));
        self.pictures
            .sort_by(|left, right| left.time.total_cmp(&right.time));

        Ok(self)
    }

    /// Why Phoenix would not start one of the picture changes, as `astral.ui.animate` says it.
    fn refusal(&self) -> Option<&'static str> {
        let mut started: Vec<(i32, Channel)> = Vec::new();

        for picture in &self.pictures {
            started.extend(
                picture
                    .from
                    .iter()
                    .map(|(channel, _)| (picture.node, *channel)),
            );
            let unset: Vec<Channel> = picture
                .to
                .iter()
                .map(|(channel, _)| *channel)
                .filter(|channel| !started.contains(&(picture.node, *channel)))
                .collect();

            if let Err(refusal) = springs::check(picture.node, &unset) {
                return Some(refusal.message());
            }

            started.extend(unset.into_iter().map(|channel| (picture.node, channel)));
        }

        None
    }
}

fn read_draft(lua: &mut Lua) -> Result<Draft, String> {
    let count = usize::try_from(lua.len(1)).unwrap_or_default();

    if count == 0 || count > MAX_CUES {
        return Err(format!("give between 1 and {MAX_CUES} cues"));
    }

    let mut draft = Draft::default();

    for position in 1..=count {
        lua.raw_get_index(1, position as Integer);
        let cue = lua.top();
        let added = draft.add_cue(lua, cue);
        lua.set_top(cue - 1);
        added.map_err(|problem| format!("cue {position}: {problem}"))?;
    }

    draft.checked()
}

fn refused(lua: &mut Lua, reason: &str) -> Outcome {
    lua.push_nil();
    lua.push_str(reason);

    Ok(2)
}

fn at_volume(sounds: Vec<CuedSound>, allowed: f64) -> Vec<CuedSound> {
    if allowed == 0.0 {
        return Vec::new();
    }

    sounds
        .into_iter()
        .map(|sound| CuedSound {
            volume: sound.volume * allowed,
            ..sound
        })
        .collect()
}

/// Checks and prepares every cue, then hands them to the phone in one piece.
pub fn play(lua: &mut Lua) -> Outcome {
    lua.check_type(1, Type::Table)?;
    let draft = read_draft(lua).map_err(|problem| format!("astral.score.play: {problem}"))?;

    if let Some(reason) = draft.refusal() {
        return refused(lua, reason);
    }

    let Sound { owner, id } = own_sound(lua);

    let score = Score {
        sounds: at_volume(draft.sounds, sound_volume::get(&owner)),
        vibration: draft.vibration,
        pictures: draft.pictures.iter().map(|picture| picture.time).collect(),
        owner,
        id,
    };

    if score.parts().is_empty() {
        return refused(lua, "the addon's sounds are turned off");
    }

    if !draft.pictures.is_empty() {
        pictures().insert(
            id,
            Pictures {
                owner: score.owner.clone(),
                waiting: draft.pictures.into_iter().enumerate().collect(),
            },
        );
    }

    let encoded = serde_json::to_string(&score).unwrap_or_default();

    match platform(Call::PlayScore { score: &encoded }) {
        Platform::Value(Value::Bool(true)) => {
            lua.push_integer(id as Integer);
            Ok(1)
        }
        Platform::Missing => {
            ended(id);
            Err("astral.score.play: scores are unavailable on this build".into())
        }
        _ => {
            ended(id);
            refused(lua, "the phone did not take the score")
        }
    }
}

/// Ends one score; the handle that calls it exists only once `play` was allowed.
pub fn stop(lua: &mut Lua) -> Outcome {
    let id = u64::try_from(lua.check_integer(1)?).map_err(|error| error.to_string())?;
    super::api::stop_sounds(unsafe { &*crate::host::plugin_of(lua) }, Some(id));

    Ok(0)
}
