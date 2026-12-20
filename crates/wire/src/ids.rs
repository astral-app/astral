use core::ffi::{CStr, c_char, c_int};
use std::sync::atomic::{AtomicU64, Ordering};

pub use astral_base::ids::{avatar_user, parse_id, prefixed};

static CURRENT_CHANNEL: AtomicU64 = AtomicU64::new(0);
static CHANNEL_CHANGED: std::sync::OnceLock<fn(u64)> = std::sync::OnceLock::new();

pub fn on_channel_change(changed: fn(u64)) {
    let _ = CHANNEL_CHANGED.set(changed);
}
static PRESSED_CHANNEL: AtomicU64 = AtomicU64::new(0);

pub fn current_channel() -> u64 {
    CURRENT_CHANNEL.load(Ordering::Relaxed)
}

#[unsafe(no_mangle)]
pub extern "C" fn astral_wire_current_channel() -> u64 {
    current_channel()
}

pub fn pressed_channel() -> u64 {
    PRESSED_CHANNEL.load(Ordering::Relaxed)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_wire_note_pressed_identifier(text: *const u8, length: usize) {
    if text.is_null() {
        return;
    }

    let identifier = unsafe { core::slice::from_raw_parts(text, length) };
    log_press(&String::from_utf8_lossy(identifier));

    if let Some(channel) = identifier
        .strip_prefix(b"navigation.channel:")
        .map(parse_id)
        .filter(|id| *id != 0)
    {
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

#[unsafe(export_name = "wireSetCurrentChannel")]
pub extern "C" fn wire_set_current_channel(channel: u64) {
    let previous = CURRENT_CHANNEL.swap(channel, Ordering::Relaxed);

    if previous != channel
        && let Some(changed) = CHANNEL_CHANGED.get()
    {
        changed(channel);
    }
}

#[unsafe(export_name = "wireAvatarUser")]
pub unsafe extern "C" fn wire_avatar_user(text: *const u8, length: usize) -> u64 {
    if text.is_null() {
        return 0;
    }

    avatar_user(unsafe { core::slice::from_raw_parts(text, length) })
}

#[unsafe(export_name = "wirePrefixed")]
pub unsafe extern "C" fn wire_prefixed(
    text: *const u8,
    length: usize,
    prefix: *const c_char,
    suffix: *mut u64,
) -> c_int {
    if text.is_null() || prefix.is_null() || suffix.is_null() {
        return 0;
    }

    let text = unsafe { core::slice::from_raw_parts(text, length) };
    let id = prefixed(text, unsafe { CStr::from_ptr(prefix) }.to_bytes()).unwrap_or(0);
    unsafe { *suffix = id };
    c_int::from(id != 0)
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
