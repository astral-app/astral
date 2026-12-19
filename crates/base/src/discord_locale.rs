use std::path::{Path, PathBuf};
use std::sync::Mutex;

const LOCALE_FILE: &str = "discord-locale";

static CURRENT: Mutex<Option<String>> = Mutex::new(None);
static STATE: Mutex<Option<PathBuf>> = Mutex::new(None);
static LEARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn locale_path(state: &Path) -> PathBuf {
    state.join(LOCALE_FILE)
}

fn set_current(locale: Option<String>) {
    *CURRENT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = locale;
}

pub fn current() -> Option<String> {
    CURRENT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

pub fn restore(state: &Path) -> Option<String> {
    *STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(state.to_owned());
    let locale = std::fs::read_to_string(locale_path(state))
        .ok()
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())?;
    set_current(Some(locale.clone()));

    Some(locale)
}

pub fn learned() -> bool {
    LEARNED.load(std::sync::atomic::Ordering::Acquire)
}

pub fn remember(locale: &str) -> bool {
    LEARNED.store(true, std::sync::atomic::Ordering::Release);
    let locale = locale.trim();

    if locale.is_empty() || current().as_deref() == Some(locale) {
        return false;
    }

    set_current(Some(locale.to_owned()));
    let state = STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();

    if let Some(state) = state {
        let _ = std::fs::write(locale_path(&state), locale);
    }

    true
}

pub fn ahead_of(preferred: &[String]) -> Vec<String> {
    current()
        .into_iter()
        .chain(preferred.iter().cloned())
        .collect()
}
