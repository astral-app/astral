use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;

use crate::app::living;
use crate::support::executor;
use crate::wire::shader::{self, Painting};

const HOST: &str = "https://astral.llc/";
const PAGES: &str = "https://astral.llc/catalog/pages/";
const MAX_PAGE_BYTES: u64 = 256 * 1024;
const MAX_SOUND_BYTES: u64 = 4 * 1024 * 1024;
const SOUND_FOLDER: &str = "sound-previews";

/// What an addon's page shows beyond the signed catalog. None of it decides what gets installed.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Details {
    pub about: String,
    pub pictures: Vec<String>,
    pub parts: Vec<Part>,
    pub options: Vec<String>,
    pub releases: Vec<Release>,
    pub samples: Vec<Sample>,
    pub sounds: Vec<Sample>,
    pub colors: Vec<String>,
    pub shader: Value,
    #[serde(skip)]
    pub painting: Option<Painting>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Part {
    pub addon: String,
    pub picture: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Release {
    pub version: String,
    pub date: String,
    pub changes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Sample {
    pub name: String,
    pub source: String,
    pub length_ms: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Loading,
    Failed,
    Ready(Box<Details>),
}

static PAGES_READ: Mutex<BTreeMap<String, State>> = Mutex::new(BTreeMap::new());

fn pages() -> MutexGuard<'static, BTreeMap<String, State>> {
    PAGES_READ.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether astral.llc has a page for `package`; addons from other repositories have only their listing.
pub fn has_page(package: &Value) -> bool {
    package["base"]
        .as_str()
        .is_some_and(|base| !base.contains("://"))
}

pub fn list_picture(kind: &str, identifier: &str, version: &str) -> String {
    format!("{PAGES}{kind}/{identifier}/list.webp?v={version}")
}

pub fn parse(contents: &[u8]) -> Option<Details> {
    let mut details = serde_json::from_slice::<Details>(contents).ok()?;
    let is_ours = |source: &str| source.starts_with(HOST);
    details.pictures.retain(|picture| is_ours(picture));
    details.parts.retain(|part| is_ours(&part.picture));
    details.samples.retain(|sample| is_ours(&sample.source));
    details.sounds.retain(|sound| is_ours(&sound.source));

    if details.shader.is_object() && shader::draws_in_pages() {
        details.painting = living::painting(&details.shader, &Value::Null).ok();
    }

    Some(details)
}

/// What is known about `key`, a `kind.identifier`, asking for its page the first time.
pub fn state(key: &str, loaded: impl FnOnce() + Send + 'static) -> State {
    if let Some(known) = pages().get(key) {
        return known.clone();
    }

    pages().insert(key.to_owned(), State::Loading);
    let key = key.to_owned();

    executor::spawn(move || {
        let found = key
            .split_once('.')
            .and_then(|(kind, identifier)| {
                let page = format!("{PAGES}{kind}/{identifier}.json");
                crate::network::http::fetch_https(&page, MAX_PAGE_BYTES)
            })
            .and_then(|contents| parse(&contents))
            .map_or(State::Failed, |details| State::Ready(Box::new(details)));
        pages().insert(key, found);
        loaded();
    });

    State::Loading
}

pub fn forget(key: &str) {
    pages().remove(key);
}

fn sound_file(source: &str) -> Option<PathBuf> {
    let name = source.rsplit('/').next()?;
    let folder = PathBuf::from(&crate::app::state::app()?.state).join(SOUND_FOLDER);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).ok()?;
    let sound = crate::network::http::fetch_https(source, MAX_SOUND_BYTES)?;
    let file = folder.join(name);
    crate::support::files::write_atomically(&file, &sound).then_some(file)
}

const UNKNOWN_LENGTH_MS: u64 = 1500;
const LONGEST_IN_A_ROW_MS: u64 = 4000;
const PAUSE_MS: u64 = 350;
const PREVIEW: &str = "sound-preview";

static PLAYING_ALL: AtomicU64 = AtomicU64::new(0);

pub fn play_all(sounds: Vec<Sample>) {
    let turn = PLAYING_ALL.fetch_add(1, Ordering::Relaxed) + 1;
    play_next(turn, sounds.into());
}

pub fn stop_playing_all() {
    PLAYING_ALL.fetch_add(1, Ordering::Relaxed);
}

fn play_next(turn: u64, mut sounds: VecDeque<Sample>) {
    if PLAYING_ALL.load(Ordering::Relaxed) != turn {
        return;
    }

    let Some(sound) = sounds.pop_front() else {
        return;
    };
    let length = if sound.length_ms == 0 {
        UNKNOWN_LENGTH_MS
    } else {
        sound.length_ms.min(LONGEST_IN_A_ROW_MS)
    };

    play(&sound.source);
    executor::after(Duration::from_millis(length + PAUSE_MS), move || {
        play_next(turn, sounds);
    });
}

/// Plays one of a sound pack's sounds before the pack is installed.
pub fn play(source: &str) {
    use crate::lua::host::{platform, platform_call::Call};
    use crate::support::playing::{Sound, Stop};

    let source = source.to_owned();
    executor::spawn(move || {
        if let Some(file) = sound_file(&source) {
            platform(Call::StopAudio {
                stop: &Stop {
                    owner: PREVIEW.to_owned(),
                    id: None,
                    fades: false,
                },
            });
            platform(Call::PlaySound {
                path: &file.to_string_lossy(),
                volume: 1.0,
                sound: &Sound {
                    owner: PREVIEW.to_owned(),
                    id: crate::lua::host::next_request(),
                },
            });
        }
    });
}
