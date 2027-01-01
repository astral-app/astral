use core::ffi::{c_char, c_int};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::exit_record::{self, EXIT_CRASHED, EXIT_ENDED, PreviousExit};
use astral_base::bridge::path;
use astral_base::files::{read_text, remove, write_atomically};
use astral_base::log::{ERROR, INFO, WARNING, log};

const FILE: &str = "launch-guard.toml";
const ROLL_BACK_AFTER: c_int = 2;
const RECOVERY_AFTER: c_int = 3;
const STAND_ASIDE_AFTER: c_int = 5;
const LAST_BEFORE_RECOVERY: i64 = RECOVERY_AFTER as i64 - 1;
const CATEGORY: &str = "default";

#[repr(C)]
#[derive(Debug, PartialEq, Eq)]
pub struct AstralLaunchVerdict {
    pub failures: c_int,
    pub roll_back: c_int,
    pub enter_recovery: c_int,
    pub failed: bool,
}

/// The versions a launch ran with. A part that could not be read is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Build {
    pub astral: String,
    pub discord: String,
}

impl Build {
    fn follows(&self, earlier: &Build) -> bool {
        let differs = |now: &str, before: &str| !now.is_empty() && now != before;

        differs(&self.astral, &earlier.astral) || differs(&self.discord, &earlier.discord)
    }

    fn completed_by(&self, earlier: &Build) -> Build {
        let known = |now: &str, before: &str| if now.is_empty() { before } else { now }.to_owned();

        Build {
            astral: known(&self.astral, &earlier.astral),
            discord: known(&self.discord, &earlier.discord),
        }
    }
}

pub struct Opening {
    pub previous: PreviousExit,
    pub verdict: AstralLaunchVerdict,
}

pub enum Start {
    WithAstral(Opening),
    WithoutAstral,
}

struct Marker {
    failures: i64,
    frozen: bool,
    shown: bool,
    unsure: bool,
    aside: bool,
    build: Build,
}

fn guard_path(directory: &Path) -> PathBuf {
    directory.join(FILE)
}

fn read_marker(contents: Option<Vec<u8>>) -> Marker {
    let Some(contents) = contents else {
        return plain(-1, &Build::default());
    };

    let parsed: Value = std::str::from_utf8(&contents)
        .ok()
        .and_then(|text| toml::from_str::<toml::Table>(text).ok())
        .and_then(|table| serde_json::to_value(table).ok())
        .unwrap_or(Value::Null);
    let object = parsed.as_object();
    let field = |name: &str| object.and_then(|object| object.get(name));

    let version = |name: &str| {
        field("build")
            .and_then(|build| build.get(name))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };

    Marker {
        failures: field("failures")
            .and_then(Value::as_i64)
            .filter(|failures| *failures >= 0)
            .unwrap_or(0),
        frozen: field("frozen").and_then(Value::as_bool).unwrap_or(false),
        shown: field("shown").and_then(Value::as_bool).unwrap_or(true),
        unsure: field("unsure").and_then(Value::as_bool).unwrap_or(false),
        aside: field("aside").and_then(Value::as_bool).unwrap_or(false),
        build: Build {
            astral: version("astral"),
            discord: version("discord"),
        },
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

    if marker.unsure {
        object.insert("unsure".into(), json!(true));
    }

    if marker.aside {
        object.insert("aside".into(), json!(true));
    }

    if marker.build != Build::default() {
        object.insert(
            "build".into(),
            json!({ "astral": marker.build.astral, "discord": marker.build.discord }),
        );
    }

    toml::to_string(&Value::Object(object))
        .unwrap_or_default()
        .into_bytes()
}

fn arm(directory: &Path, marker: &Marker) -> bool {
    let _ = std::fs::create_dir_all(directory);
    let armed = write_atomically(&guard_path(directory), &marker_json(marker));

    if !armed {
        log(ERROR, CATEGORY, "Failed to arm the launch guard.");
    }

    armed
}

fn plain(failures: i64, build: &Build) -> Marker {
    Marker {
        failures,
        frozen: false,
        shown: true,
        unsure: false,
        aside: false,
        build: build.clone(),
    }
}

fn needs_recovery(failures: c_int) -> c_int {
    c_int::from(failures >= RECOVERY_AFTER)
}

/// Counts this launch and tells whether astral may start, before anything of astral runs.
pub fn open(directory: &Path, build: &Build) -> Start {
    let marker = read_marker(read_text(&guard_path(directory)));

    if marker.aside && !build.follows(&marker.build) {
        return Start::WithoutAstral;
    }

    let previous = exit_record::read(directory);
    let verdict = begin(directory, previous.kind, build);
    let stands_aside = verdict.failures >= STAND_ASIDE_AFTER;

    if !stands_aside || previous.kind != EXIT_CRASHED {
        exit_record::clear(directory);
    }

    if !stands_aside {
        return Start::WithAstral(Opening { previous, verdict });
    }

    log(
        WARNING,
        CATEGORY,
        "Discord also closed at launch with every addon off, so astral stays out of it.",
    );
    arm(
        directory,
        &Marker {
            aside: true,
            ..plain(
                i64::from(verdict.failures),
                &build.completed_by(&marker.build),
            )
        },
    );

    Start::WithoutAstral
}

/// Counts failed launches from here on as if there had been this many.
pub fn count_from(directory: &Path, failures: i64) -> bool {
    let marker = read_marker(read_text(&guard_path(directory)));

    arm(directory, &plain(failures, &marker.build))
}

/// Lets astral start again at the next launch, with addons off until that launch is healthy.
pub fn try_again(directory: &Path) -> bool {
    count_from(directory, LAST_BEFORE_RECOVERY)
}

pub fn begin(directory: &Path, previous: c_int, build: &Build) -> AstralLaunchVerdict {
    let mut marker = read_marker(read_text(&guard_path(directory)));

    if build.follows(&marker.build) {
        marker.failures = marker.failures.min(LAST_BEFORE_RECOVERY);
    }

    let build = build.completed_by(&marker.build);
    let mut recorded = marker.failures;

    let unseen = !marker.shown || marker.unsure && previous != EXIT_CRASHED;

    if recorded >= 0 && unseen && !marker.frozen {
        log(
            INFO,
            CATEGORY,
            "Discord's previous launch ran only in the background and never showed; it does not count.",
        );
        arm(directory, &plain(recorded, &build));
        return AstralLaunchVerdict {
            failures: recorded as c_int,
            roll_back: 0,
            enter_recovery: needs_recovery(recorded as c_int),
            failed: false,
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

    arm(directory, &plain(i64::from(failures), &build));

    AstralLaunchVerdict {
        failures,
        roll_back: c_int::from(failures == ROLL_BACK_AFTER),
        enter_recovery: needs_recovery(failures),
        failed: failures > 0,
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

pub fn succeeded(directory: &Path) -> bool {
    remove(&guard_path(directory))
}

pub unsafe fn astral_launch_guard_succeed(directory: *const c_char, length: usize) -> c_int {
    c_int::from(succeeded(path(directory, length)))
}

pub unsafe fn astral_launch_guard_mark_hidden(directory: *const c_char, length: usize) -> c_int {
    c_int::from(update(path(directory, length), |marker| {
        marker.shown = false;
        true
    }))
}

pub unsafe fn astral_launch_guard_mark_shown(directory: *const c_char, length: usize) -> c_int {
    c_int::from(update(path(directory, length), |marker| {
        let hidden = !marker.shown || marker.unsure;
        marker.shown = true;
        marker.unsure = false;
        hidden
    }))
}

pub unsafe fn astral_launch_guard_mark_unsure(directory: *const c_char, length: usize) -> c_int {
    c_int::from(update(path(directory, length), |marker| {
        marker.shown = true;
        marker.unsure = true;
        true
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exit_record::EXIT_UNKNOWN;

    const KILLS: u64 = 40;

    fn verdict(failures: c_int, roll_back: c_int, enter_recovery: c_int) -> AstralLaunchVerdict {
        AstralLaunchVerdict {
            failures,
            roll_back,
            enter_recovery,
            failed: failures > 0,
        }
    }

    fn build(astral: &str, discord: &str) -> Build {
        Build {
            astral: astral.into(),
            discord: discord.into(),
        }
    }

    fn started(directory: &Path, build: &Build) -> Option<c_int> {
        match open(directory, build) {
            Start::WithAstral(opening) => Some(opening.verdict.failures),
            Start::WithoutAstral => None,
        }
    }

    fn crash_until_aside(directory: &Path, build: &Build) {
        let launches: Vec<Option<c_int>> = (0..6).map(|_| started(directory, build)).collect();
        assert_eq!(
            launches,
            [Some(0), Some(1), Some(2), Some(3), Some(4), None]
        );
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
                    begin(directory, EXIT_CRASHED, &build("1", "300")),
                    verdict(
                        failures,
                        c_int::from(failures == 2),
                        c_int::from(failures >= 3)
                    )
                );
            }

            assert_eq!(unsafe { astral_launch_guard_succeed(text, length) }, 1);
            assert_eq!(
                begin(directory, EXIT_CRASHED, &build("1", "300")),
                verdict(0, 0, 0)
            );
        });
    }

    #[test]
    fn a_launch_in_the_background_does_not_end_recovery() {
        with_directory("hidden", |directory, (text, length)| {
            for _ in 0..=3 {
                begin(directory, EXIT_CRASHED, &build("1", "300"));
            }

            unsafe { astral_launch_guard_mark_hidden(text, length) };
            assert_eq!(
                begin(directory, EXIT_CRASHED, &build("1", "300")),
                AstralLaunchVerdict {
                    failed: false,
                    ..verdict(3, 0, 1)
                }
            );
        });
    }

    #[test]
    fn astral_stands_aside_after_two_failed_recovery_launches_and_stays_there() {
        with_directory("aside", |directory, _| {
            let build = build("1", "300");
            crash_until_aside(directory, &build);

            for _ in 0..3 {
                assert_eq!(started(directory, &build), None);
            }
        });
    }

    #[test]
    fn a_healthy_launch_keeps_astral_from_standing_aside() {
        with_directory("healthy", |directory, (text, length)| {
            let build = build("1", "300");

            for _ in 0..3 {
                for failures in 0..5 {
                    assert_eq!(started(directory, &build), Some(failures));
                }

                assert_eq!(unsafe { astral_launch_guard_succeed(text, length) }, 1);
            }
        });
    }

    #[test]
    fn launches_that_never_showed_do_not_count() {
        with_directory("unseen", |directory, (text, length)| {
            let build = build("1", "300");

            for _ in 0..5 {
                started(directory, &build);
            }

            for _ in 0..4 {
                unsafe { astral_launch_guard_mark_hidden(text, length) };
                assert_eq!(started(directory, &build), Some(4));
            }
        });
    }

    #[test]
    fn a_start_that_may_be_unseen_counts_only_when_it_crashes_or_shows() {
        with_directory("unsure", |directory, (text, length)| {
            let build = build("1", "300");
            let unsure = || unsafe { astral_launch_guard_mark_unsure(text, length) };
            begin(directory, EXIT_UNKNOWN, &build);

            for _ in 0..4 {
                unsure();
                assert_eq!(begin(directory, EXIT_UNKNOWN, &build).failures, 0);
            }

            unsure();
            assert_eq!(begin(directory, EXIT_CRASHED, &build).failures, 1);

            unsure();
            unsafe { astral_launch_guard_mark_shown(text, length) };
            assert_eq!(begin(directory, EXIT_UNKNOWN, &build).failures, 2);
        });
    }

    #[test]
    fn a_new_version_of_either_app_brings_astral_back_with_addons_off() {
        for newer in [build("2", "300"), build("1", "301")] {
            with_directory("newer", |directory, _| {
                crash_until_aside(directory, &build("1", "300"));
                assert_eq!(started(directory, &newer), Some(3));
                assert_eq!(started(directory, &newer), Some(4));
                assert_eq!(started(directory, &newer), None);
                assert_eq!(started(directory, &newer), None);
            });
        }
    }

    #[test]
    fn an_unreadable_version_changes_nothing() {
        with_directory("unread", |directory, _| {
            crash_until_aside(directory, &build("1", "300"));
            assert_eq!(started(directory, &build("1", "")), None);
            assert_eq!(started(directory, &build("1", "300")), None);
        });
        with_directory("unread-first", |directory, _| {
            started(directory, &build("1", "300"));

            for _ in 0..4 {
                started(directory, &build("1", ""));
            }

            assert_eq!(started(directory, &build("1", "")), None);
            assert_eq!(started(directory, &build("1", "300")), None);
        });
    }

    #[test]
    fn trying_again_starts_with_addons_off_and_stands_aside_again() {
        with_directory("again", |directory, _| {
            let build = build("1", "300");
            crash_until_aside(directory, &build);
            assert!(try_again(directory));
            assert_eq!(started(directory, &build), Some(3));
            assert_eq!(started(directory, &build), Some(4));
            assert_eq!(started(directory, &build), None);
        });
    }

    #[test]
    fn an_update_of_astral_starts_a_long_row_of_failures_over() {
        with_directory("older-row", |directory, _| {
            std::fs::create_dir_all(directory).unwrap();
            std::fs::write(guard_path(directory), "failures = 9\n").unwrap();
            assert_eq!(started(directory, &build("2", "300")), Some(3));
        });
    }

    #[test]
    fn a_kill_between_counting_and_standing_aside_still_stands_aside() {
        with_directory("killed", |directory, _| {
            let build = build("1", "300");

            for _ in 0..5 {
                started(directory, &build);
            }

            assert_eq!(begin(directory, EXIT_CRASHED, &build).failures, 5);
            assert_eq!(started(directory, &build), None);
            assert_eq!(started(directory, &build), None);
        });
    }

    #[cfg(unix)]
    #[test]
    fn a_kill_at_any_moment_leaves_a_whole_guard() {
        with_directory("sigkill", |directory, _| {
            let build = build("1", "300");
            started(directory, &build);

            for round in 0..KILLS {
                let child = unsafe { libc::fork() };
                assert!(child >= 0);

                if child == 0 {
                    loop {
                        started(directory, &build);
                        started(directory, &build);
                        try_again(directory);
                    }
                }

                std::thread::sleep(std::time::Duration::from_micros(500 + round * 137));
                let mut status = 0;

                unsafe {
                    libc::kill(child, libc::SIGKILL);
                    libc::waitpid(child, &raw mut status, 0);
                }

                let text = std::fs::read_to_string(guard_path(directory)).unwrap();
                toml::from_str::<toml::Table>(&text).unwrap();
                let marker = read_marker(Some(text.into_bytes()));
                assert_eq!(marker.build, build);
                assert!(marker.failures >= 0);
                assert!(!marker.aside || marker.failures >= i64::from(STAND_ASIDE_AFTER));
            }
        });
    }

    #[test]
    fn a_damaged_guard_starts_astral() {
        with_directory("damaged", |directory, _| {
            let build = build("1", "300");
            crash_until_aside(directory, &build);

            for damaged in ["", "failures = ", "aside = 3", "\u{0}"] {
                std::fs::write(guard_path(directory), damaged).unwrap();
                assert_eq!(started(directory, &build), Some(1));
            }
        });
    }

    #[test]
    fn the_last_crash_waits_until_astral_is_back() {
        with_directory("crash", |directory, _| {
            let build = build("1", "300");

            for _ in 0..5 {
                started(directory, &build);
            }

            std::fs::write(
                exit_record::file(directory),
                "crashed\n5\n11\nSIGSEGV at 0x0\n#00 0x1",
            )
            .unwrap();
            assert_eq!(started(directory, &build), None);
            try_again(directory);

            let Start::WithAstral(opening) = open(directory, &build) else {
                panic!("astral stayed aside");
            };

            assert_eq!(opening.previous.crash.unwrap().trace, "#00 0x1");
            assert!(!exit_record::file(directory).exists());
        });
    }
}
