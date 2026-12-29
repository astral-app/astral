use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::lua::enums::Event;
use crate::lua::host::listening;

const FILE: &str = "expected-listeners";
const LONGEST_WAIT: Duration = Duration::from_secs(3);
const REMEMBERED: [Event; 3] = [Event::ShareReceive, Event::NotificationPush, Event::Gateway];

#[derive(Default)]
struct Launch {
    path: PathBuf,
    expected: BTreeSet<String>,
    deadline: Option<Instant>,
}

pub struct ExpectedListeners {
    launch: Mutex<Launch>,
    started: Condvar,
}

static LISTENERS: ExpectedListeners = ExpectedListeners::new();

impl Default for ExpectedListeners {
    fn default() -> Self {
        Self::new()
    }
}

impl ExpectedListeners {
    pub const fn new() -> Self {
        Self {
            launch: Mutex::new(Launch {
                path: PathBuf::new(),
                expected: BTreeSet::new(),
                deadline: None,
            }),
            started: Condvar::new(),
        }
    }

    fn launch(&self) -> MutexGuard<'_, Launch> {
        self.launch.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn launching(&self, state: &Path, longest_wait: Duration) {
        let path = state.join(FILE);
        let expected = std::fs::read_to_string(&path)
            .map(|text| text.lines().map(str::to_owned).collect())
            .unwrap_or_default();

        *self.launch() = Launch {
            path,
            expected,
            deadline: Some(Instant::now() + longest_wait),
        };
    }

    pub fn addons_started(&self) {
        self.launch().deadline = None;
        self.started.notify_all();
    }

    /// Whether addons that are still starting listened to the event last time.
    pub fn expects(&self, event: Event) -> bool {
        let launch = self.launch();

        launch.deadline.is_some() && launch.expected.contains(event.value())
    }

    pub fn wait_for(&self, event: Event) {
        let mut launch = self.launch();

        while let Some(deadline) = launch.deadline {
            let left = deadline.saturating_duration_since(Instant::now());

            if left.is_zero() || !launch.expected.contains(event.value()) {
                return;
            }

            launch = self
                .started
                .wait_timeout(launch, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    pub fn remember(&self, listened: impl Fn(Event) -> bool) {
        let mut launch = self.launch();

        if launch.deadline.is_some() || launch.path.as_os_str().is_empty() {
            return;
        }

        let listened: BTreeSet<String> = REMEMBERED
            .into_iter()
            .filter(|event| listened(*event))
            .map(|event| event.value().to_owned())
            .collect();

        if listened == launch.expected {
            return;
        }

        let text: String = listened.iter().map(|event| format!("{event}\n")).collect();

        if crate::support::files::write_atomically(&launch.path, text.as_bytes()) {
            launch.expected = listened;
        } else {
            super::host::log(&format!("Failed to write {}", launch.path.display()));
        }
    }
}

pub fn launching(state: &Path) {
    LISTENERS.launching(state, LONGEST_WAIT);
}

pub fn addons_started() {
    LISTENERS.addons_started();
}

pub fn remember() {
    let reads_gateway = super::needs_gateway_events();

    LISTENERS.remember(|event| match event {
        Event::Gateway => reads_gateway,
        _ => listening(event),
    });
}

pub fn expects(event: Event) -> bool {
    LISTENERS.expects(event)
}

pub fn listens(event: Event) -> bool {
    LISTENERS.wait_for(event);

    listening(event)
}
