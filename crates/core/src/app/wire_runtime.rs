use crate::lua::enums::MediaKind;
use crate::wire::out::Out;
use crate::wire::playback::{Change, Playback};
use crate::wire::runtime::{Runtime, SavedMedia};

struct AppRuntime;

impl Runtime for AppRuntime {
    fn command_icon(&self, url: &str) -> Option<String> {
        super::network::command_icon(url)
    }

    fn has_media_save_handlers(&self) -> bool {
        super::network::has_media_save_handlers()
    }

    fn choose_saved_media(&self, url: &str, kind: MediaKind) -> SavedMedia {
        let choice = super::network::choose_saved_media(url, kind);

        SavedMedia {
            url: choice.url,
            album: choice.album,
        }
    }

    fn file_saved_media(&self, album: &str, since_ms: i64) -> bool {
        super::host::request(super::host::Request::FileSavedMedia { album, since_ms }).flag()
    }

    fn busy_fallbacks(&self) -> u64 {
        crate::lua::host::hooks::busy_fallbacks()
    }

    fn audio_playback(&self, change: Change, playback: &Playback) {
        crate::lua::host::events::emit_audio_playback(change, playback);
    }

    fn deliver(&self, out: Out) {
        super::phoenix_nodes::deliver(out);
    }

    fn root_set(&self, root: i32) {
        super::toasts::note_root(root);
    }

    fn children_replaced(&self, parent: i32) -> bool {
        if parent == super::toasts::anchor_in_use() {
            super::toasts::root_children_replaced();
            return true;
        }

        if super::overlays::hosts_in_use().contains(&parent) {
            super::overlays::host_children_replaced(parent);
        }

        false
    }
}

pub fn install() {
    crate::wire::runtime::install(&AppRuntime);
}
