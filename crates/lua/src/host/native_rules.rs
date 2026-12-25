use serde_json::Value;

use super::{Plugin, private_text};
use crate::handle::Lua;
use crate::plugins::capability::Capability;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    Open,
    Needs(Capability),
    Withheld,
}

const MODULES: &[(&str, Rule)] = &[
    ("Announcer", Rule::Open),
    ("AppReview", Rule::Open),
    ("AppState", Rule::Open),
    ("BackgroundSync", Rule::Needs(Capability::Background)),
    ("BackgroundTask", Rule::Needs(Capability::Background)),
    ("Browser", Rule::Open),
    ("BundledMusic", Rule::Needs(Capability::Audio)),
    ("Clipboard", Rule::Needs(Capability::UiClipboard)),
    ("DeviceInfo", Rule::Open),
    ("DeviceSilentMode", Rule::Needs(Capability::Audio)),
    ("Diagnostics", Rule::Open),
    ("FoldableLayout", Rule::Open),
    ("FrameTrace", Rule::Open),
    ("Haptics", Rule::Needs(Capability::UiHaptics)),
    ("ImageLoads", Rule::Open),
    ("Images", Rule::Open),
    ("KeyCommands", Rule::Open),
    ("Keyboard", Rule::Open),
    ("Linking", Rule::Open),
    ("Lottie", Rule::Open),
    ("Orientation", Rule::Open),
    ("Perf", Rule::Open),
    ("ScreenWakeLock", Rule::Needs(Capability::Background)),
    ("SystemOverlay", Rule::Open),
    ("TextMetrics", Rule::Open),
    ("Timing", Rule::Open),
    ("UserActivity", Rule::Open),
];

const METHODS: &[(&str, &str, Rule)] = &[
    ("AppIcon", "current", Rule::Open),
    ("Browser", "clearWebsiteData", Rule::Withheld),
    ("Browser", "closeAuthSession", Rule::Withheld),
    ("Browser", "openAuthSession", Rule::Withheld),
    ("DiscordVariants", "current", Rule::Open),
    ("DiscordVariants", "installed", Rule::Open),
    ("MediaPicker", "capture", Rule::Needs(Capability::Camera)),
    ("Scanner", "scanQr", Rule::Needs(Capability::Camera)),
    ("Voice", "playBundledSound", Rule::Needs(Capability::Audio)),
    ("Voice", "playSound", Rule::Needs(Capability::Audio)),
    ("Voice", "recordStart", Rule::Needs(Capability::Microphone)),
    ("Voice", "recordStop", Rule::Needs(Capability::Microphone)),
    ("Voice", "stopSound", Rule::Needs(Capability::Audio)),
    (
        "Voice",
        "watchInputLevel",
        Rule::Needs(Capability::Microphone),
    ),
];

const WEB_SCHEMES: [&str; 4] = ["http:", "https:", "ws:", "wss:"];
const DEEPEST_ARGUMENT: usize = 32;

/// What an addon may do with one of Phoenix's native methods; one astral does not know stays withheld.
pub fn rule(module: &str, method: &str) -> Rule {
    METHODS
        .iter()
        .find(|(owner, name, _)| (*owner, *name) == (module, method))
        .map(|(_, _, rule)| *rule)
        .or_else(|| {
            MODULES
                .iter()
                .find(|(name, _)| *name == module)
                .map(|(_, rule)| *rule)
        })
        .unwrap_or(Rule::Withheld)
}

#[derive(Debug, PartialEq, Eq)]
enum Place {
    Web,
    App,
    File,
}

fn place(text: &str) -> Option<Place> {
    let text = text
        .replace(char::is_control, "")
        .trim_start()
        .to_ascii_lowercase();

    if text.starts_with("file:") || (text.starts_with('/') && !text.starts_with("//")) {
        return Some(Place::File);
    }

    if text.starts_with("//") || WEB_SCHEMES.iter().any(|scheme| text.starts_with(scheme)) {
        return Some(Place::Web);
    }

    text.split_once("://")
        .is_some_and(|(scheme, _)| !scheme.contains(char::is_whitespace))
        .then_some(Place::App)
}

fn texts<'a>(value: &'a Value, depth: usize, found: &mut Vec<&'a str>) -> Result<(), String> {
    if depth > DEEPEST_ARGUMENT {
        return Err("the arguments are nested too deeply".into());
    }

    match value {
        Value::String(text) => found.push(text),
        Value::Array(items) => {
            for item in items {
                texts(item, depth + 1, found)?;
            }
        }
        Value::Object(fields) => {
            for item in fields.values() {
                texts(item, depth + 1, found)?;
            }
        }
        _ => {}
    }

    Ok(())
}

fn check_text(lua: &Lua, text: &str, call: &str) -> Result<bool, String> {
    match place(text) {
        None => Ok(false),
        Some(Place::File) => Err(format!(
            "{call}: addons cannot name a file on the phone; use astral.files"
        )),
        Some(Place::App) => private_text::check(lua, text, call).map(|()| false),
        Some(Place::Web) => {
            super::require_network_host(lua, text, call)?;
            private_text::check(lua, text, call)?;
            Ok(true)
        }
    }
}

/// Every permission a call needs, after checking each address it names like any other request.
pub fn needed(
    lua: &Lua,
    plugin: &Plugin,
    name: (&str, &str),
    arguments: &Value,
    body: &str,
    call: &str,
) -> Result<Vec<Capability>, String> {
    if plugin.internal {
        return Ok(Vec::new());
    }

    let mut needed = match rule(name.0, name.1) {
        Rule::Open => Vec::new(),
        Rule::Needs(capability) => vec![capability],
        Rule::Withheld => {
            return Err(format!(
                "{call}: '{}.{}' can carry sign-in, payment or private data, or has an astral function of its own, and is withheld",
                name.0, name.1
            ));
        }
    };

    let mut found = vec![body];
    texts(arguments, 0, &mut found).map_err(|problem| format!("{call}: {problem}"))?;
    let mut reaches_web = false;

    for text in found {
        reaches_web |= check_text(lua, text, call)?;
    }

    if reaches_web {
        needed.push(Capability::Network);
    }

    Ok(needed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn methods_nobody_listed_are_withheld() {
        for (module, method) in [
            ("Networking", "request"),
            ("WebSocket", "open"),
            ("Storage", "get"),
            ("Database", "scan"),
            ("Contacts", "read"),
            ("MediaPicker", "library"),
            ("Voice", "connect"),
            ("StoreKit", "purchase"),
            ("Browser", "openAuthSession"),
            ("AppIcon", "set"),
            ("SomethingNew", "run"),
            ("", ""),
        ] {
            assert_eq!(rule(module, method), Rule::Withheld, "{module}.{method}");
        }
    }

    #[test]
    fn recording_and_capturing_need_their_own_permission() {
        for (module, method, capability) in [
            ("Voice", "recordStart", Capability::Microphone),
            ("MediaPicker", "capture", Capability::Camera),
            ("Scanner", "scanQr", Capability::Camera),
            ("Clipboard", "getString", Capability::UiClipboard),
        ] {
            assert_eq!(rule(module, method), Rule::Needs(capability));
        }

        assert_eq!(rule("Browser", "open"), Rule::Open);
    }

    #[test]
    fn addresses_and_files_are_told_from_plain_text() {
        for (text, wanted) in [
            ("https://a.test/", Some(Place::Web)),
            (" \nHTTPS:a.test", Some(Place::Web)),
            ("ht\ttps://a.test", Some(Place::Web)),
            ("wss://a.test", Some(Place::Web)),
            ("//a.test/x", Some(Place::Web)),
            ("discord://-/settings", Some(Place::App)),
            ("file:///var/x", Some(Place::File)),
            ("/var/x", Some(Place::File)),
            ("read https://a.test", None),
            ("note: hello", None),
            ("", None),
        ] {
            assert_eq!(place(text), wanted, "{text}");
        }
    }
}
