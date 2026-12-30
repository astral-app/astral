use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use super::host::{self, Request};
use super::state::app;
use crate::lua::host::next_request;
use crate::lua::host::{Platform, platform, platform_call::Call};
use crate::support::playing::{Sound, Stop};

const OWNER: &str = "sound-pack";

static REPLACED: Mutex<Replaced> = Mutex::new(Replaced::new());

/// The sounds astral plays in place of Discord's, by the name of Discord's sound.
#[derive(Default)]
pub struct Replaced {
    playing: BTreeMap<String, u64>,
}

impl Replaced {
    pub const fn new() -> Self {
        Self {
            playing: BTreeMap::new(),
        }
    }

    pub fn started(&mut self, sound: &str, id: u64) {
        self.playing.insert(sound.to_owned(), id);
    }

    /// The sounds to end when Discord stops `sound`, or every sound.
    pub fn stopped(&mut self, sound: Option<&str>) -> Vec<u64> {
        match sound {
            Some(sound) => self.playing.remove(sound).into_iter().collect(),
            None => core::mem::take(&mut self.playing).into_values().collect(),
        }
    }
}

fn replaced<T>(work: impl FnOnce(&mut Replaced) -> T) -> T {
    work(&mut REPLACED.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Plays the sound pack's file for one of Discord's sounds, and tells whether there is one.
pub fn play(sound: &str) -> bool {
    let Some((path, volume)) = app().and_then(|current| current.pack_sound(sound)) else {
        return false;
    };

    let id = next_request();
    let played = platform(Call::PlaySound {
        path: &path,
        volume,
        sound: &Sound {
            owner: OWNER.to_owned(),
            id,
        },
    });

    if matches!(played, Platform::Missing) {
        return false;
    }

    replaced(|replaced| replaced.started(sound, id));

    true
}

pub fn stop(sound: Option<&str>) {
    for id in replaced(|replaced| replaced.stopped(sound)) {
        host::request(Request::StopAudio {
            stop: &Stop {
                owner: OWNER.to_owned(),
                id: Some(id),
                fades: true,
            },
        });
    }
}
