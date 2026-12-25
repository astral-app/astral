use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    ROW_ACTION, ROW_INFO, ROW_LINK, array, flag, page, plugin_with_id, row, section, string,
};
use crate::settings::model::{Page, Row};
use crate::support::translations::tr;

pub const ROUTE: &str = "recent-changes";
pub const SWITCH: &str = "switch.";
const UNDO: &str = "change-undo.";
const CLEAR: &str = "changes-clear";
const FILE: &str = "settings-history.toml";
const KEPT: usize = 50;
const TOGETHER_SECONDS: i64 = 10;
const LONGEST_SHOWN: usize = 40;
const SET_ENABLED: &str = "setEnabled";

/// astral's own switches whose press only changes a setting, so pressing them again undoes it.
const SWITCHES: [&str; 8] = [
    "developer-mode",
    "ask-permissions",
    "auto-update",
    "update-notifications",
    "daily-updates",
    "staff-devtools",
    "forward-notifications",
    "fps-overlay",
];

/// A way to pick something, with how to list the choices and read the current one.
struct Pick {
    method: &'static str,
    list: &'static str,
    active: &'static str,
    title: &'static str,
}

const PICKS: [Pick; 6] = [
    Pick {
        method: "applyTheme",
        list: "themes",
        active: "activeTheme",
        title: "ASTRAL_BUNDLE_THEME",
    },
    Pick {
        method: "selectIconPack",
        list: "iconPacks",
        active: "activeIconPack",
        title: "ASTRAL_BUNDLE_ICONS",
    },
    Pick {
        method: "selectEmojiPack",
        list: "emojiPacks",
        active: "activeEmojiPack",
        title: "ASTRAL_BUNDLE_EMOJI",
    },
    Pick {
        method: "selectFontPack",
        list: "fontPacks",
        active: "activeFontPack",
        title: "ASTRAL_FONTS",
    },
    Pick {
        method: "selectSoundPack",
        list: "soundPacks",
        active: "activeSoundPack",
        title: "ASTRAL_BUNDLE_SOUNDS",
    },
    Pick {
        method: "selectShader",
        list: "shaders",
        active: "activeShader",
        title: "ASTRAL_BUNDLE_SHADER",
    },
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct State {
    value: Value,
    /// Empty when the value is not shown, such as a text that may be private.
    shown: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Change {
    seconds: i64,
    method: String,
    /// What the method changes: an addon and a setting, or an astral switch with its page.
    target: Vec<String>,
    place: String,
    title: String,
    before: State,
    after: State,
    #[serde(default)]
    undone: bool,
}

#[derive(Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    changes: VecDeque<Change>,
}

struct Seen {
    place: String,
    title: String,
    state: State,
}

struct History {
    changes: VecDeque<Change>,
    file: Option<PathBuf>,
}

static HISTORY: Mutex<History> = Mutex::new(History {
    changes: VecDeque::new(),
    file: None,
});

static UNDOING: AtomicBool = AtomicBool::new(false);

fn state_file() -> Option<PathBuf> {
    crate::app::state::app().map(|current| Path::new(&current.state).join(FILE))
}

fn history() -> MutexGuard<'static, History> {
    let mut history = HISTORY.lock().unwrap_or_else(PoisonError::into_inner);
    let file = state_file();

    if history.file != file {
        history.changes = file
            .as_ref()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .and_then(|text| toml::from_str::<Stored>(&text).ok())
            .unwrap_or_default()
            .changes;
        history.file = file;
    }

    history
}

fn save(history: &History) {
    let Some(file) = &history.file else {
        return;
    };

    let stored = Stored {
        changes: history.changes.clone(),
    };

    let written = toml::to_string(&stored)
        .is_ok_and(|text| crate::support::files::write_atomically(file, text.as_bytes()));

    if !written {
        crate::app::host::log(&format!("Failed to write {}", file.display()));
    }
}

fn on_or_off(on: bool) -> State {
    State {
        value: json!(on),
        shown: tr(if on {
            "ASTRAL_CLOUD_SYNC_ON"
        } else {
            "ASTRAL_CLOUD_SYNC_OFF"
        })
        .to_owned(),
    }
}

fn with_key(entries: &[Value], key: &str) -> Option<Value> {
    entries
        .iter()
        .find(|entry| string(entry, "key") == key)
        .cloned()
}

fn number_state(value: &Value) -> State {
    State {
        value: value.clone(),
        shown: value.to_string().trim_end_matches(".0").to_owned(),
    }
}

fn choice_state(entry: &Value) -> State {
    let value = string(entry, "value");
    let shown = array(entry, "options")
        .iter()
        .find(|option| string(option, "value") == value)
        .map(|option| string(option, "title"))
        .unwrap_or_default();

    State {
        value: json!(value),
        shown,
    }
}

fn text_state(entry: &Value) -> State {
    let value = string(entry, "value");
    let shown = if flag(entry, "color") {
        value.clone()
    } else {
        String::new()
    };

    State {
        value: json!(value),
        shown,
    }
}

fn setting_state(method: &str, plugin: &Value, key: &str) -> Option<(String, State)> {
    if method == "setText" {
        let entry = with_key(&array(plugin, "textSettings"), key)?;
        return Some((string(&entry, "title"), text_state(&entry)));
    }

    let entry = with_key(&array(plugin, "switches"), key)?;

    let state = match method {
        "setSwitch" => on_or_off(flag(&entry, "on")),
        "setNumber" => number_state(&entry["value"]),
        "setChoice" => choice_state(&entry),
        _ => return None,
    };

    Some((string(&entry, "title"), state))
}

fn picked(pick: &Pick) -> Seen {
    let active = super::host_text(pick.active);
    let shown = super::host_list(pick.list)
        .iter()
        .find(|entry| string(entry, "id") == active)
        .map_or_else(|| active.clone(), |entry| string(entry, "name"));

    Seen {
        place: "astral".to_owned(),
        title: tr(pick.title).to_owned(),
        state: State {
            value: json!(active),
            shown,
        },
    }
}

fn astral_switch(target: &[String]) -> Option<Seen> {
    let [route, key] = target else {
        return None;
    };

    let row = super::model(route)
        .sections
        .into_iter()
        .flat_map(|section| section.rows)
        .find(|row| row.key == *key)?;

    Some(Seen {
        place: "astral".to_owned(),
        title: row.title,
        state: on_or_off(row.on),
    })
}

fn seen(method: &str, target: &[String]) -> Option<Seen> {
    if method == SWITCH {
        return astral_switch(target);
    }

    if let Some(pick) = PICKS.iter().find(|pick| pick.method == method) {
        return Some(picked(pick));
    }

    let plugin = plugin_with_id(target.first()?)?;
    let place = string(&plugin, "name");

    if method == SET_ENABLED {
        return Some(Seen {
            title: place.clone(),
            place,
            state: on_or_off(flag(&plugin, "enabled")),
        });
    }

    let (title, state) = setting_state(method, &plugin, target.get(1)?)?;

    Some(Seen {
        place,
        title,
        state,
    })
}

fn is_watched(method: &str) -> bool {
    matches!(method, "setSwitch" | "setNumber" | "setChoice" | "setText")
        || PICKS.iter().any(|pick| pick.method == method)
}

fn target_of(method: &str, arguments: &Value) -> Vec<String> {
    if PICKS.iter().any(|pick| pick.method == method) {
        return Vec::new();
    }

    arguments
        .as_array()
        .into_iter()
        .flatten()
        .take(2)
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn add(changes: &mut VecDeque<Change>, mut change: Change) {
    let continued = changes.back().is_some_and(|last| {
        !last.undone
            && last.method == change.method
            && last.target == change.target
            && change.seconds - last.seconds <= TOGETHER_SECONDS
    });

    if continued && let Some(last) = changes.pop_back() {
        change.before = last.before;
    }

    if change.before.value == change.after.value {
        return;
    }

    changes.push_back(change);
    let extra = changes.len().saturating_sub(KEPT);
    changes.drain(..extra);
}

fn noted<T>(method: &str, target: Vec<String>, work: impl FnOnce() -> T) -> T {
    if UNDOING.load(Ordering::Acquire) {
        return work();
    }

    let before = seen(method, &target);
    let result = work();

    if let (Some(before), Some(after)) = (before, seen(method, &target)) {
        let mut history = history();
        add(
            &mut history.changes,
            Change {
                seconds: crate::app::now_seconds(),
                method: method.to_owned(),
                target,
                place: after.place,
                title: after.title,
                before: before.state,
                after: after.state,
                undone: false,
            },
        );
        save(&history);
    }

    result
}

/// Runs a call to the host and remembers what it changed, when it is one that changes a setting.
pub(super) fn around(method: &str, arguments: &Value, work: impl FnOnce() -> Value) -> Value {
    if is_watched(method) {
        noted(method, target_of(method, arguments), work)
    } else {
        work()
    }
}

pub(super) fn enabling(identifier: &str, work: impl FnOnce()) {
    noted(SET_ENABLED, vec![identifier.to_owned()], work);
}

/// Runs a press and remembers the switch it flipped, when it is one of astral's own.
pub(super) fn pressing<T>(route: &str, key: &str, work: impl FnOnce() -> T) -> T {
    let is_own = key
        .strip_prefix(SWITCH)
        .is_some_and(|name| SWITCHES.contains(&name));

    if is_own {
        noted(SWITCH, vec![route.to_owned(), key.to_owned()], work)
    } else {
        work()
    }
}

fn restore(change: &Change, wanted: &Value) {
    if change.method == SWITCH {
        let is_there = seen(SWITCH, &change.target).is_some_and(|now| now.state.value == *wanted);

        if let ([route, key], false) = (change.target.as_slice(), is_there) {
            super::action(route, key, std::sync::Arc::new(|| {}));
        }

        return;
    }

    let mut arguments: Vec<Value> = change.target.iter().map(|part| json!(part)).collect();
    arguments.push(wanted.clone());
    super::host(&change.method, &Value::Array(arguments));
}

fn flip(position: usize) {
    let Some(change) = history().changes.get(position).cloned() else {
        return;
    };

    let wanted = if change.undone {
        &change.after.value
    } else {
        &change.before.value
    };

    UNDOING.store(true, Ordering::Release);
    restore(&change, wanted);
    UNDOING.store(false, Ordering::Release);

    let mut history = history();

    if let Some(kept) = history.changes.get_mut(position) {
        kept.undone = !change.undone;
    }

    save(&history);
}

pub(super) fn action(key: &str) -> bool {
    if key == CLEAR {
        let mut history = history();
        history.changes.clear();
        save(&history);
        return true;
    }

    let Some(position) = key
        .strip_prefix(UNDO)
        .and_then(|position| position.parse().ok())
    else {
        return false;
    };

    flip(position);
    true
}

fn short(text: &str) -> String {
    if text.chars().count() <= LONGEST_SHOWN {
        return text.to_owned();
    }

    let kept: String = text.chars().take(LONGEST_SHOWN).collect();
    format!("{kept}…")
}

fn values(change: &Change) -> Option<String> {
    let (before, after) = if change.undone {
        (&change.after.shown, &change.before.shown)
    } else {
        (&change.before.shown, &change.after.shown)
    };

    (!before.is_empty() && !after.is_empty())
        .then(|| format!("{} → {}", short(before), short(after)))
}

fn change_row(position: usize, change: &Change) -> Row {
    let place = (change.place != change.title).then(|| change.place.clone());
    let subtitle: Vec<String> = [
        values(change),
        place,
        Some(super::local_time(change.seconds)),
    ]
    .into_iter()
    .flatten()
    .collect();
    let button = if change.undone {
        "ASTRAL_REDO"
    } else {
        "ASTRAL_UNDO"
    };

    row(&format!("change.{position}"), &change.title, "", ROW_INFO)
        .subtitle(subtitle.join(" · "))
        .button(format!("{UNDO}{position}"), tr(button), false)
}

pub(super) fn link_row() -> Row {
    row(
        ROUTE,
        tr("ASTRAL_RECENT_CHANGES"),
        "res://ic_mana_retry",
        ROW_LINK,
    )
}

pub(super) fn changes_page() -> Page {
    let changes = history().changes.clone();
    let mut rows: Vec<Row> = changes
        .iter()
        .enumerate()
        .rev()
        .map(|(position, change)| change_row(position, change))
        .collect();

    if rows.is_empty() {
        rows.push(row(
            "no-changes",
            tr("ASTRAL_RECENT_CHANGES_EMPTY"),
            "res://ic_mana_circle_check",
            ROW_INFO,
        ));
    }

    let mut sections = vec![section("", rows)];

    if !changes.is_empty() {
        sections.push(section(
            "",
            vec![row(
                CLEAR,
                tr("ASTRAL_RECENT_CHANGES_CLEAR"),
                "res://ic_mana_trash",
                ROW_ACTION,
            )],
        ));
    }

    page(tr("ASTRAL_RECENT_CHANGES"), sections)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(seconds: i64, key: &str, before: i64, after: i64) -> Change {
        let state = |value: i64| number_state(&json!(value));

        Change {
            seconds,
            method: "setNumber".to_owned(),
            target: vec!["astral.test".to_owned(), key.to_owned()],
            place: "Test".to_owned(),
            title: key.to_owned(),
            before: state(before),
            after: state(after),
            undone: false,
        }
    }

    fn ends(changes: &VecDeque<Change>) -> Vec<(&str, &str)> {
        changes
            .iter()
            .map(|change| (change.before.shown.as_str(), change.after.shown.as_str()))
            .collect()
    }

    #[test]
    fn a_dragged_slider_is_one_change() {
        let mut changes = VecDeque::new();
        add(&mut changes, change(100, "size", 1, 2));
        add(&mut changes, change(101, "size", 2, 5));
        add(&mut changes, change(102, "other", 0, 1));
        add(&mut changes, change(200, "other", 1, 3));
        assert_eq!(ends(&changes), [("1", "5"), ("0", "1"), ("1", "3")]);
    }

    #[test]
    fn a_change_taken_back_at_once_is_forgotten() {
        let mut changes = VecDeque::new();
        add(&mut changes, change(100, "size", 1, 2));
        add(&mut changes, change(103, "size", 2, 1));
        assert!(changes.is_empty());
    }

    #[test]
    fn only_the_newest_changes_are_kept() {
        let mut changes = VecDeque::new();

        for index in 0..60 {
            add(&mut changes, change(index * 100, "size", index, index + 1));
        }

        assert_eq!(changes.len(), KEPT);
        assert_eq!(changes[0].before.shown, "10");
    }

    #[test]
    fn changes_survive_a_restart() {
        let changes = VecDeque::from([change(1, "size", 1, 2)]);
        let text = toml::to_string(&Stored {
            changes: changes.clone(),
        })
        .expect("write");
        assert_eq!(
            toml::from_str::<Stored>(&text).expect("read").changes,
            changes
        );
    }

    #[test]
    fn a_private_text_is_not_shown() {
        let entry = json!({ "value": "my key", "color": false });
        assert_eq!(text_state(&entry).shown, "");
        assert_eq!(
            text_state(&json!({ "value": "#FFFFFF", "color": true })).shown,
            "#FFFFFF"
        );
    }
}
