use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub use astral_base::ids::{avatar_user, parse_id, prefixed};

static CURRENT_CHANNEL: AtomicU64 = AtomicU64::new(0);
static CHANNEL_CHANGED: std::sync::OnceLock<fn(u64)> = std::sync::OnceLock::new();
static CHANNEL_OPENED: std::sync::OnceLock<fn(u64)> = std::sync::OnceLock::new();

pub fn on_channel_change(changed: fn(u64)) {
    let _ = CHANNEL_CHANGED.set(changed);
}

pub fn on_channel_open(opened: fn(u64)) {
    let _ = CHANNEL_OPENED.set(opened);
}

static PRESSED_CHANNEL: AtomicU64 = AtomicU64::new(0);
static CHANNEL_ROW_PRESSED_LAST: AtomicBool = AtomicBool::new(false);

/// The rows whose long press opens a channel's menu: a server's channels, then direct messages.
const CHANNEL_ROWS: [&str; 2] = ["navigation.channel:", "dm.row:"];

pub fn is_channel_row(identifier: &str) -> bool {
    CHANNEL_ROWS
        .iter()
        .any(|prefix| identifier.starts_with(prefix))
}

pub fn current_channel() -> u64 {
    CURRENT_CHANNEL.load(Ordering::Relaxed)
}

pub fn astral_wire_current_channel() -> u64 {
    current_channel()
}

pub fn pressed_channel() -> u64 {
    PRESSED_CHANNEL.load(Ordering::Relaxed)
}

pub fn channel_row_pressed_last() -> bool {
    CHANNEL_ROW_PRESSED_LAST.load(Ordering::Relaxed)
}

/// A press on something without an identifier, which is no channel's row either.
pub fn note_unnamed_press() {
    CHANNEL_ROW_PRESSED_LAST.store(false, Ordering::Relaxed);
}

pub unsafe fn astral_wire_note_pressed_identifier(text: *const u8, length: usize) {
    if text.is_null() {
        return;
    }

    let identifier = unsafe { core::slice::from_raw_parts(text, length) };
    log_press(&String::from_utf8_lossy(identifier));

    let channel = CHANNEL_ROWS
        .iter()
        .find_map(|prefix| identifier.strip_prefix(prefix.as_bytes()))
        .map(parse_id)
        .filter(|id| *id != 0);

    CHANNEL_ROW_PRESSED_LAST.store(channel.is_some(), Ordering::Relaxed);

    if let Some(channel) = channel {
        PRESSED_CHANNEL.store(channel, Ordering::Relaxed);
    }

    if identifier.starts_with(crate::identifiers::STICKER_BUTTON_PREFIX.as_bytes()) {
        remember_press(&String::from_utf8_lossy(identifier));
    }
}

static LAST_PRESS: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn last_press() -> Option<String> {
    LAST_PRESS.lock().ok()?.clone()
}

pub fn remember_press(identifier: &str) {
    if let Ok(mut last) = LAST_PRESS.lock() {
        *last = Some(identifier.to_owned());
    }
}

pub fn wire_set_current_channel(channel: u64) {
    let previous = CURRENT_CHANNEL.swap(channel, Ordering::Relaxed);

    if previous == channel {
        return;
    }

    if let Some(changed) = CHANNEL_CHANGED.get() {
        changed(channel);
    }

    if channel != 0
        && let Some(opened) = CHANNEL_OPENED.get()
    {
        opened(channel);
    }
}

const PRESS_LOG_CAPACITY: usize = 256;

static PRESS_LOG: std::sync::Mutex<std::collections::VecDeque<(u64, String)>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());

pub fn log_press(identifier: &str) {
    if let Ok(mut log) = PRESS_LOG.lock() {
        let sequence = log.back().map_or(1, |(sequence, _)| sequence + 1);

        if log.len() == PRESS_LOG_CAPACITY {
            log.pop_front();
        }

        log.push_back((sequence, identifier.to_owned()));
    }
}

pub fn presses_after(after: u64) -> Vec<(u64, String)> {
    PRESS_LOG
        .lock()
        .map(|log| {
            log.iter()
                .filter(|(sequence, _)| *sequence > after)
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}
