use std::sync::OnceLock;

use super::out::Out;
use super::playback::{Change, Playback};
use astral_types::enums::MediaKind;

#[derive(Default)]
pub struct SavedMedia {
    pub url: Option<String>,
    pub album: Option<String>,
}

/// What the rewriter needs from the app and the Lua host; installed once at startup.
/// Until then every call takes the detached default.
pub trait Runtime: Send + Sync {
    fn command_icon(&self, _url: &str) -> Option<String> {
        None
    }

    fn has_media_save_handlers(&self) -> bool {
        false
    }

    fn choose_saved_media(&self, _url: &str, _kind: MediaKind) -> SavedMedia {
        SavedMedia::default()
    }

    fn file_saved_media(&self, _album: &str, _since_ms: i64) -> bool {
        false
    }

    /// Counts hook calls that returned a fallback because the Lua VM was busy.
    fn busy_fallbacks(&self) -> u64 {
        0
    }

    fn audio_playback(&self, _change: Change, _playback: &Playback) {}

    fn deliver(&self, _out: Out) {}

    fn root_set(&self, _root: i32) {}

    /// Returns true when the app owned `parent` and the identifier scan should skip it.
    fn children_replaced(&self, _parent: i32) -> bool {
        false
    }
}

struct Detached;

impl Runtime for Detached {}

static RUNTIME: OnceLock<&'static dyn Runtime> = OnceLock::new();

pub fn install(runtime: &'static dyn Runtime) {
    let _ = RUNTIME.set(runtime);
}

pub fn runtime() -> &'static dyn Runtime {
    RUNTIME.get().copied().unwrap_or(&Detached)
}
