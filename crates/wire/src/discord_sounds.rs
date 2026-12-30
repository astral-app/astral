use core::ffi::c_int;

use super::host_names;
use super::media_save::text_fields;

const CALL_HEADER: usize = 16;
const CALL_KIND: u8 = 1;
const SOUND_METHODS: [&str; 2] = ["Voice.playSound", "Voice.playBundledSound"];
const STOP_METHODS: [&str; 2] = ["Voice.stopSound", "Voice.stopAllSounds"];

pub type SoundFilter = unsafe fn(*const u8, usize) -> c_int;

/// Hears the name of a sound Discord stops, or nothing when it names none and all of them end.
pub type SoundStopper = fn(Option<&str>);

static FILTER: crate::abi::Callback = crate::abi::Callback::new();
static STOPPER: crate::abi::Callback = crate::abi::Callback::new();

pub fn astral_discord_sounds_set_filter(filter: Option<SoundFilter>) {
    FILTER.set(filter);
}

pub fn on_stop(stopper: Option<SoundStopper>) {
    STOPPER.set(stopper);
}

fn calls_voice(frame: &[u8], methods: &[&str]) -> bool {
    if frame.len() < CALL_HEADER || frame[0] != CALL_KIND {
        return false;
    }

    let module = u16::from_le_bytes([frame[2], frame[3]]);
    let method = u32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]);

    host_names::number("Voice") == Some(module)
        && methods
            .iter()
            .any(|name| host_names::number(name).map(u32::from) == Some(method))
}

fn stem(text: &str) -> String {
    let file = text
        .split(['?', '#'])
        .next()
        .unwrap_or(text)
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(text);

    file.rsplit_once('.')
        .map_or(file, |(stem, _)| stem)
        .to_owned()
}

fn first_name(frame: &[u8]) -> Option<String> {
    text_fields(frame)?
        .into_iter()
        .map(|(_, text)| stem(&text))
        .find(|name| !name.is_empty())
}

pub fn sound_name(frame: &[u8]) -> Option<String> {
    if !calls_voice(frame, &SOUND_METHODS) {
        return None;
    }

    first_name(frame)
}

/// Passes on that Discord stops a sound, as astral may be playing another in its place.
pub fn observe(frame: &[u8]) {
    let Some(stopper) = STOPPER.get::<SoundStopper>() else {
        return;
    };

    if calls_voice(frame, &STOP_METHODS) {
        stopper(first_name(frame).as_deref());
    }
}

pub fn silenced(frame: &[u8]) -> bool {
    let Some(filter) = FILTER.get::<SoundFilter>() else {
        return false;
    };

    sound_name(frame).is_some_and(|name| unsafe { filter(name.as_ptr(), name.len()) } != 0)
}
