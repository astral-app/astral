use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use astral_sounds::{MAX_NOTES, Phrase, PhraseNote, Voice};

use super::api::{Outcome, field_text, play_sound, table_number};
use crate::handle::Lua;
use crate::plugins::capability::Capability;

const MOST_FILES: usize = 64;
const LENGTH: f64 = 900.0;
const BRIGHTNESS: f64 = 0.4;
const VOICE: &str = "bell";

/// The tunes that are ready to play, the least recently played one first.
struct Ready {
    folder: PathBuf,
    names: VecDeque<u64>,
}

static READY: Mutex<Option<Ready>> = Mutex::new(None);

fn ready() -> MutexGuard<'static, Option<Ready>> {
    READY.lock().unwrap_or_else(PoisonError::into_inner)
}

fn path_of(folder: &Path, name: u64) -> PathBuf {
    folder.join(format!("{name:016x}.wav"))
}

fn name_of(phrase: &Phrase) -> u64 {
    let mut hasher = DefaultHasher::new();
    serde_json::to_string(phrase)
        .unwrap_or_default()
        .hash(&mut hasher);

    hasher.finish()
}

fn emptied(folder: PathBuf) -> Ready {
    let _ = std::fs::remove_dir_all(&folder);

    Ready {
        folder,
        names: VecDeque::new(),
    }
}

impl Ready {
    fn keep(&mut self, name: u64, phrase: &Phrase) -> Result<(), String> {
        let sound = phrase.wav()?;

        std::fs::create_dir_all(&self.folder)
            .and_then(|()| std::fs::write(path_of(&self.folder, name), sound))
            .map_err(|error| format!("the tune was not saved: {error}"))?;

        if self.names.len() >= MOST_FILES
            && let Some(oldest) = self.names.pop_front()
        {
            let _ = std::fs::remove_file(path_of(&self.folder, oldest));
        }

        Ok(())
    }

    fn file(&mut self, phrase: &Phrase) -> Result<PathBuf, String> {
        let name = name_of(phrase);

        match self.names.iter().position(|known| *known == name) {
            Some(at) => {
                self.names.remove(at);
            }
            None => self.keep(name, phrase)?,
        }

        self.names.push_back(name);

        Ok(path_of(&self.folder, name))
    }
}

/// Finds the sound file of a phrase, and writes it when it is not there yet.
pub(super) fn file(phrase: &Phrase) -> Result<PathBuf, String> {
    let folder = super::api::notes_root().ok_or("this build cannot keep tunes")?;
    let mut ready = ready();

    if ready.as_ref().is_none_or(|ready| ready.folder != folder) {
        *ready = Some(emptied(folder));
    }

    ready
        .as_mut()
        .map_or_else(|| Err(String::new()), |ready| ready.file(phrase))
}

fn read_note(lua: &mut Lua, index: i32, fallback: Voice) -> Result<PhraseNote, String> {
    let voice = match field_text(lua, index, "voice") {
        Some(name) => {
            Voice::named(&name).ok_or("voice is soft, bell, wood, glass or retro".to_owned())?
        }
        None => fallback,
    };

    Ok(PhraseNote {
        time: table_number(lua, index, "time").unwrap_or(0.0),
        pitch: table_number(lua, index, "pitch").ok_or("pitch is missing")?,
        strength: table_number(lua, index, "strength").unwrap_or(1.0),
        voice,
    })
}

/// Reads the notes at `list` with the sound options of the table at `options`.
pub(super) fn read_phrase(lua: &mut Lua, list: i32, options: i32) -> Result<Phrase, String> {
    lua.check_type(list, crate::api::Type::Table)?;
    let voice = field_text(lua, options, "voice").unwrap_or_else(|| VOICE.to_owned());
    let voice = Voice::named(&voice).ok_or("voice is soft, bell, wood, glass or retro")?;
    let count = usize::try_from(lua.len(list)).unwrap_or_default();

    if count > MAX_NOTES {
        return Err(format!("give between 1 and {MAX_NOTES} notes"));
    }

    let mut notes = Vec::with_capacity(count);

    for index in 1..=count {
        lua.raw_get_index(list, index as crate::api::Integer);
        let top = lua.top();
        let note = read_note(lua, top, voice);
        lua.pop(1);
        notes.push(note.map_err(|problem| format!("note {index}: {problem}"))?);
    }

    let phrase = Phrase {
        notes,
        length: table_number(lua, options, "length").unwrap_or(LENGTH),
        brightness: table_number(lua, options, "brightness").unwrap_or(BRIGHTNESS),
        echo: table_number(lua, options, "echo").unwrap_or(0.0),
    };

    phrase.check()?;

    Ok(phrase)
}

pub fn play(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Audio)?;
    let named = |problem: String| format!("astral.audio.notes: {problem}");
    let phrase = read_phrase(lua, 1, 2).map_err(named)?;
    let path = file(&phrase).map_err(named)?;

    play_sound(lua, "astral.audio.notes", &path.to_string_lossy())
}

/// Makes a tune ready in the background, so that it starts at once later.
pub fn prepare(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Audio)?;
    let phrase =
        read_phrase(lua, 1, 2).map_err(|problem| format!("astral.audio.prepare: {problem}"))?;
    crate::support::executor::spawn(move || file(&phrase));

    Ok(0)
}
