use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use super::host::{self, Request};
use super::state::app;
use crate::lua::host::{Platform, platform, platform_call::Call};

static REPLACED: Mutex<Replaced> = Mutex::new(Replaced::new());

/// The files astral plays in place of Discord's sounds, by the name of the sound.
#[derive(Default)]
pub struct Replaced {
    files: BTreeMap<String, String>,
}

impl Replaced {
    pub const fn new() -> Self {
        Self {
            files: BTreeMap::new(),
        }
    }

    pub fn started(&mut self, sound: &str, file: &str) {
        self.files.insert(sound.to_owned(), file.to_owned());
    }

    /// The files to end when Discord stops `sound`, or every sound.
    pub fn stopped(&mut self, sound: Option<&str>) -> Vec<String> {
        match sound {
            Some(sound) => self.files.remove(sound).into_iter().collect(),
            None => core::mem::take(&mut self.files).into_values().collect(),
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

    let played = platform(Call::PlaySound {
        path: &path,
        volume,
    });

    if matches!(played, Platform::Missing) {
        return false;
    }

    replaced(|replaced| replaced.started(sound, &path));

    true
}

pub fn stop(sound: Option<&str>) {
    for path in replaced(|replaced| replaced.stopped(sound)) {
        host::request(Request::StopSound { path: &path });
    }
}
