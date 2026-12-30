use core::ffi::{c_char, c_int};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::exit_record::EXIT_ENDED;
use astral_base::bridge::path;
use astral_base::files::{read_text, remove, write_atomically};
use astral_base::log::{ERROR, INFO, WARNING, log};

const FILE: &str = "launch-guard.toml";
const ROLL_BACK_AFTER: c_int = 2;
const RECOVERY_AFTER: c_int = 3;
const CATEGORY: &str = "default";

#[repr(C)]
#[derive(Debug, PartialEq, Eq)]
pub struct AstralLaunchVerdict {
    pub failures: c_int,
    pub roll_back: c_int,
    pub enter_recovery: c_int,
}

struct Marker {
    failures: i64,
    frozen: bool,
    shown: bool,
}

fn guard_path(directory: &Path) -> PathBuf {
    directory.join(FILE)
}

fn read_marker(contents: Option<Vec<u8>>) -> Marker {
    let Some(contents) = contents else {
        return Marker {
            failures: -1,
            frozen: false,
            shown: true,
        };
    };

    let parsed: Value = std::str::from_utf8(&contents)
        .ok()
        .and_then(|text| toml::from_str::<toml::Table>(text).ok())
        .and_then(|table| serde_json::to_value(table).ok())
        .unwrap_or(Value::Null);
    let object = parsed.as_object();
    let field = |name: &str| object.and_then(|object| object.get(name));

    Marker {
        failures: field("failures")
            .and_then(Value::as_i64)
            .filter(|failures| *failures >= 0)
            .unwrap_or(0),
        frozen: field("frozen").and_then(Value::as_bool).unwrap_or(false),
        shown: field("shown").and_then(Value::as_bool).unwrap_or(true),
    }
}

fn marker_json(marker: &Marker) -> Vec<u8> {
    let mut object = Map::new();
    object.insert("failures".into(), json!(marker.failures));

    if marker.frozen {
        object.insert("frozen".into(), json!(true));
    }

    if !marker.shown {
        object.insert("shown".into(), json!(false));
    }

    toml::to_string(&Value::Object(object))
        .unwrap_or_default()
        .into_bytes()
}

fn arm(directory: &Path, marker: &Marker) {
    let _ = std::fs::create_dir_all(directory);

    if !write_atomically(&guard_path(directory), &marker_json(marker)) {
        log(ERROR, CATEGORY, "Failed to arm the launch guard.");
    }
}

fn plain(failures: i64) -> Marker {
    Marker {
        failures,
        frozen: false,
        shown: true,
    }
}

fn needs_recovery(failures: c_int) -> c_int {
    c_int::from(failures >= RECOVERY_AFTER)
}

pub fn begin(directory: &Path, previous: c_int) -> AstralLaunchVerdict {
    let marker = read_marker(read_text(&guard_path(directory)));
    let mut recorded = marker.failures;

    if recorded >= 0 && !marker.shown && !marker.frozen {
        log(
            INFO,
            CATEGORY,
            "Discord's previous launch ran only in the background and never showed; it does not count.",
        );
        arm(directory, &plain(recorded));
        return AstralLaunchVerdict {
            failures: recorded as c_int,
            roll_back: 0,
            enter_recovery: needs_recovery(recorded as c_int),
        };
    }

    if recorded >= 0 && marker.frozen {
        log(
            WARNING,
            CATEGORY,
            "Discord's previous launch never rendered its first screen.",
        );
    } else if recorded >= 0 && previous == EXIT_ENDED {
        log(
            INFO,
            CATEGORY,
            "Discord's previous launch was closed before it was healthy, without crashing.",
        );
        recorded = -1;
    }

    let failures = (recorded + 1) as c_int;

    if failures > 0 {
        log(
            WARNING,
            CATEGORY,
            &format!("Discord's previous launch ended before it was healthy; {failures} in a row."),
        );
    }

    arm(directory, &plain(i64::from(failures)));

    AstralLaunchVerdict {
        failures,
        roll_back: c_int::from(failures == ROLL_BACK_AFTER),
        enter_recovery: needs_recovery(failures),
    }
}

fn update(directory: &Path, change: impl FnOnce(&mut Marker) -> bool) -> bool {
    let file = guard_path(directory);
    let mut marker = read_marker(read_text(&file));

    if marker.failures < 0 {
        return false;
    }

    if !change(&mut marker) {
        return true;
    }

    write_atomically(&file, &marker_json(&marker))
}

pub unsafe fn astral_launch_guard_succeed(directory: *const c_char, length: usize) -> c_int {
    c_int::from(remove(&guard_path(path(directory, length))))
}

pub unsafe fn astral_launch_guard_mark_hidden(directory: *const c_char, length: usize) -> c_int {
    c_int::from(update(path(directory, length), |marker| {
        marker.shown = false;
        true
    }))
}

pub unsafe fn astral_launch_guard_mark_shown(directory: *const c_char, length: usize) -> c_int {
    c_int::from(update(path(directory, length), |marker| {
        let hidden = !marker.shown;
        marker.shown = true;
        hidden
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exit_record::EXIT_CRASHED;

    fn verdict(failures: c_int, roll_back: c_int, enter_recovery: c_int) -> AstralLaunchVerdict {
        AstralLaunchVerdict {
            failures,
            roll_back,
            enter_recovery,
        }
    }

    fn with_directory(name: &str, check: impl FnOnce(&Path, (*const c_char, usize))) {
        let directory =
            std::env::temp_dir().join(format!("astral-launch-guard-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        let text = directory.to_string_lossy().into_owned();
        check(&directory, (text.as_ptr().cast(), text.len()));
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn recovery_lasts_until_a_launch_is_healthy() {
        with_directory("lasting", |directory, (text, length)| {
            for failures in 0..=10 {
                assert_eq!(
                    begin(directory, EXIT_CRASHED),
                    verdict(
                        failures,
                        c_int::from(failures == 2),
                        c_int::from(failures >= 3)
                    )
                );
            }

            assert_eq!(unsafe { astral_launch_guard_succeed(text, length) }, 1);
            assert_eq!(begin(directory, EXIT_CRASHED), verdict(0, 0, 0));
        });
    }

    #[test]
    fn a_launch_in_the_background_does_not_end_recovery() {
        with_directory("hidden", |directory, (text, length)| {
            for _ in 0..=3 {
                begin(directory, EXIT_CRASHED);
            }

            unsafe { astral_launch_guard_mark_hidden(text, length) };
            assert_eq!(begin(directory, EXIT_CRASHED), verdict(3, 0, 1));
        });
    }
}
