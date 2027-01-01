use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

/// How often to look anyway, should the system miss a change.
const LOOK_ANYWAY: Duration = Duration::from_secs(2);

const QUIET: Duration = Duration::from_millis(30);
const LONGEST_WRITING: Duration = Duration::from_millis(400);

/// Waits until files change. It only says when to look, never what changed.
pub struct SavedFiles {
    changes: Receiver<()>,
    watcher: Option<RecommendedWatcher>,
    without_events: Duration,
}

impl SavedFiles {
    /// Watches folders with everything in them, except for changes below one of the `ignored` names. Where the system
    /// reports nothing, it says to look every `without_events`.
    pub fn in_folders(
        folders: &[PathBuf],
        ignored: &'static [&'static str],
        without_events: Duration,
    ) -> Self {
        let (tell, changes) = channel();

        let matters = move |path: &Path| {
            !path
                .components()
                .any(|part| ignored.iter().any(|name| part.as_os_str() == *name))
        };

        let watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
            let changed = event.is_ok_and(|event| {
                !matches!(event.kind, EventKind::Access(_))
                    && event.paths.iter().any(|path| matters(path))
            });

            if changed {
                let _ = tell.send(());
            }
        })
        .and_then(|mut watcher| {
            for folder in folders {
                watcher.watch(folder, RecursiveMode::Recursive)?;
            }

            Ok(watcher)
        })
        .ok();

        Self {
            changes,
            watcher,
            without_events,
        }
    }

    /// Returns once a file changed, or when it is time to look anyway.
    pub fn wait(&self) {
        if self.watcher.is_none() {
            std::thread::sleep(self.without_events);
            return;
        }

        if self.changes.recv_timeout(LOOK_ANYWAY) == Err(RecvTimeoutError::Disconnected) {
            std::thread::sleep(self.without_events);
        }
    }

    /// Returns once nothing changed for a moment, as editors save in several steps.
    pub fn settle(&self) {
        let started = Instant::now();

        while started.elapsed() < LONGEST_WRITING && self.changes.recv_timeout(QUIET).is_ok() {}
    }
}
