use std::collections::BTreeSet;
use std::sync::PoisonError;
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};

use super::host_log::Heard;
use super::host_names;

pub type TapHandler = fn(Value);

const EVENT_FRAME: u8 = 3;
const EVENT_MARK: char = '@';

const OPEN_EVENTS: [&str; 48] = [
    "accessibilityService",
    "announcementFinished",
    "app",
    "appIcon",
    "appInactive",
    "appearance",
    "backgroundSync",
    "backgroundUploads",
    "cacheSize",
    "connected",
    "datePickerDialog",
    "exportProgress",
    "foldSeam",
    "fontScale",
    "frameTimes",
    "hardwareKeyboard",
    "imageLoad",
    "imageSize",
    "keyboardSettled",
    "languageInstall",
    "libraryChanged",
    "memory",
    "modalNavBar",
    "musicLoad",
    "navBar",
    "network",
    "pinsMeasured",
    "playFinished",
    "prefersCrossFade",
    "recordPermission",
    "reduceMotion",
    "resolution",
    "rtcRegionLatency",
    "saved",
    "scene",
    "screenReader",
    "screenshot",
    "shake",
    "silentMode",
    "stall",
    "systemOverlay",
    "thermalState",
    "timeChanged",
    "transcode",
    "transcodeProgress",
    "turnStats",
    "updates",
    "upload",
];

/// Native modules whose calls carry no login, payment, stored or private data.
const OPEN_MODULES: [&str; 32] = [
    "Announcer",
    "AppIcon",
    "AppReview",
    "AppState",
    "BackgroundSync",
    "BackgroundTask",
    "Browser",
    "BundledMusic",
    "Data",
    "DeviceInfo",
    "DeviceSilentMode",
    "Diagnostics",
    "DiscordVariants",
    "FoldableLayout",
    "FrameTrace",
    "Haptics",
    "ImageLoads",
    "Images",
    "KeyCommands",
    "Keyboard",
    "Linking",
    "Lottie",
    "Media",
    "MediaTranscoder",
    "Orientation",
    "Perf",
    "ScreenWakeLock",
    "SystemOverlay",
    "Timing",
    "Tracking",
    "UserActivity",
    "Updates",
];

const WITHHELD_METHODS: [&str; 2] = ["Browser.closeAuthSession", "Browser.openAuthSession"];

static TAPPED_EVENTS: RwLock<BTreeSet<u16>> = RwLock::new(BTreeSet::new());
static TAPPED: RwLock<BTreeSet<u16>> = RwLock::new(BTreeSet::new());
static HANDLER: RwLock<Option<TapHandler>> = RwLock::new(None);
static LIBRARY_HANDLER: RwLock<Option<TapHandler>> = RwLock::new(None);
static LIBRARY_WATCHED: AtomicBool = AtomicBool::new(false);
const LIBRARY_EVENT: &str = "@library";

pub fn set_handler(handler: TapHandler) {
    *HANDLER.write().unwrap_or_else(PoisonError::into_inner) = Some(handler);
}

pub fn set_library_handler(handler: TapHandler) {
    *LIBRARY_HANDLER
        .write()
        .unwrap_or_else(PoisonError::into_inner) = Some(handler);
}

pub fn watch_library() {
    LIBRARY_WATCHED.store(true, Ordering::Release);
}

fn observe_library(number: u16, frame: &[u8]) {
    if !LIBRARY_WATCHED.load(Ordering::Acquire) || host_names::number(LIBRARY_EVENT) != Some(number)
    {
        return;
    }

    let Some(handler) = *LIBRARY_HANDLER
        .read()
        .unwrap_or_else(PoisonError::into_inner)
    else {
        return;
    };

    if let Some(listing) = super::host_log::event_arguments(frame) {
        handler(listing.arguments);
    }
}

pub fn set_modules(modules: impl IntoIterator<Item = u16>) {
    *TAPPED.write().unwrap_or_else(PoisonError::into_inner) = modules.into_iter().collect();
}

pub fn set_events(events: impl IntoIterator<Item = u16>) {
    *TAPPED_EVENTS
        .write()
        .unwrap_or_else(PoisonError::into_inner) = events.into_iter().collect();
}

pub fn watches_events() -> bool {
    LIBRARY_WATCHED.load(Ordering::Acquire)
        || super::uploads::waits()
        || !TAPPED_EVENTS
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
}

pub fn is_event(name: &str) -> bool {
    name.starts_with(EVENT_MARK)
}

/// Whether addons may not hear this module's calls or this event.
pub fn is_withheld(name: &str) -> bool {
    match name.strip_prefix(EVENT_MARK) {
        Some(event) => !OPEN_EVENTS.contains(&event),
        None => !OPEN_MODULES.contains(&name),
    }
}

fn report(mut call: Value, heard: Heard) {
    let Some(handler) = *HANDLER.read().unwrap_or_else(PoisonError::into_inner) else {
        return;
    };

    call["arguments"] = heard.arguments;

    if heard.shortened {
        call["shortened"] = json!(true);
    }

    handler(call);
}

pub fn observe_event(frame: &[u8]) {
    if frame.first() != Some(&EVENT_FRAME) || frame.len() < 6 {
        return;
    }

    let number = u16::from_le_bytes([frame[4], frame[5]]);
    observe_library(number, frame);

    if !TAPPED_EVENTS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .contains(&number)
    {
        return;
    }

    let Some((name, _)) = host_names::matching(&EVENT_MARK.to_string())
        .into_iter()
        .find(|(name, known)| *known == number && is_event(name) && !is_withheld(name))
    else {
        return;
    };

    let Some(heard) = super::host_log::event_arguments(frame) else {
        return;
    };

    report(json!({ "module": name }), heard);
}

pub fn module_number(name: &str) -> Option<u16> {
    host_names::number(name)
}

fn method_name(module: &str, method: u16) -> String {
    let prefix = format!("{module}.");

    host_names::matching(&prefix)
        .into_iter()
        .find(|(name, number)| *number == method && name.starts_with(&prefix))
        .map_or_else(
            || method.to_string(),
            |(name, _)| name[prefix.len()..].to_owned(),
        )
}

/// A method astral cannot name counts as withheld in a module that has withheld ones.
fn is_withheld_method(module: &str, method: &str) -> bool {
    let is_unnamed = method.bytes().all(|byte| byte.is_ascii_digit());

    WITHHELD_METHODS
        .iter()
        .filter_map(|name| name.split_once('.'))
        .any(|(owner, withheld)| owner == module && (is_unnamed || withheld == method))
}

/// The module with this number, if its calls carry no login, payment, stored or private data.
pub(super) fn open_module(module: u16) -> Option<&'static str> {
    OPEN_MODULES
        .into_iter()
        .find(|name| host_names::number(name) == Some(module))
}

pub fn observe(frame: &[u8]) {
    if frame.len() < 4 {
        return;
    }

    let module = u16::from_le_bytes([frame[2], frame[3]]);

    if !TAPPED
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .contains(&module)
    {
        return;
    }

    let Some(module) = open_module(module) else {
        return;
    };

    let Some((_, method, heard)) = super::host_log::tapped_call(frame) else {
        return;
    };

    let method = method_name(module, method);

    if is_withheld_method(module, &method) {
        return;
    }

    report(json!({ "module": module, "method": method }), heard);
}
