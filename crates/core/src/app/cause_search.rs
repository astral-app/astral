use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::recovery;
use super::state::app;
use crate::lua::host as lua_host;

use crate::plugins::cause_search::{
    End, Search, Stage, Step, Suspect, forget, most_launches, read, save,
};

use crate::support::question::Question;
use crate::support::translations::{tr, tr_with};

const FEWEST_SUSPECTS: usize = 2;
const FIRST_RECOVERY_LAUNCH: i64 = 3;

struct Current {
    search: Option<Search>,
    ended: Option<End>,
}

static CURRENT: Mutex<Current> = Mutex::new(Current {
    search: None,
    ended: None,
});

static READY: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Launch {
    Ordinary,
    WithoutAddons,
    Trial,
}

fn current() -> MutexGuard<'static, Current> {
    CURRENT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn state() -> Option<&'static Path> {
    app().map(|current| Path::new(&current.state))
}

pub fn searching() -> bool {
    current().search.is_some()
}

fn count_failures_from(state: &Path, failures: i64) {
    crate::diagnostics::launch_guard::count_from(state, failures);
}

/// Continues the search with what the last launch showed. The launch guard counts from zero while it runs.
pub(super) fn open(state: &Path, crashed: bool) -> Launch {
    let Some(search) = read(state) else {
        return Launch::Ordinary;
    };

    let step = match search.opened(crashed) {
        Step::Next(search) => {
            if search.stage() != Stage::WithoutAddons {
                count_failures_from(state, 0);
            }

            if save(state, &search) {
                Step::Next(search)
            } else {
                Step::Ended(End::NoSingleAddon)
            }
        }
        ended @ Step::Ended(_) => ended,
    };

    match step {
        Step::Next(search) => {
            let launch = if search.stage() == Stage::WithoutAddons {
                Launch::WithoutAddons
            } else {
                Launch::Trial
            };

            lua_host::run_only(Some(search.running()));
            current().search = Some(search);
            launch
        }
        Step::Ended(end) => {
            if end != End::AlsoWithoutAddons {
                count_failures_from(state, FIRST_RECOVERY_LAUNCH);
            }

            forget(state);
            current().ended = Some(end);
            Launch::WithoutAddons
        }
    }
}

fn close_discord() {
    crate::settings::store::flush();

    #[cfg(unix)]
    if !app().is_some_and(super::in_studio) {
        unsafe { libc::_exit(0) };
    }
}

fn ask_to_go_on() {
    let question = Question {
        title: tr("ASTRAL_CAUSE_NEXT_TITLE").into(),
        message: tr("ASTRAL_CAUSE_NEXT").into(),
        confirm: tr("ASTRAL_CAUSE_CLOSE_DISCORD").into(),
        cancel: tr("ASTRAL_NOT_NOW").into(),
        ..Question::default()
    };

    super::questions::ask_to(&question, || {
        if searching() {
            close_discord();
        }
    });
}

fn say(title: String, message: String) {
    let question = Question {
        title,
        message,
        confirm: tr("ASTRAL_RECOVERY_RESUME").into(),
        cancel: tr("ASTRAL_RECOVERY_KEEP_PAUSED").into(),
        ..Question::default()
    };

    super::questions::ask_to(&question, recovery::resume);
}

fn announce(end: &End) {
    match end {
        End::Named(cause) => super::host::toast(
            &tr_with(
                "ASTRAL_CAUSE_FOUND",
                &[("name", recovery::addon_name(cause))],
            ),
            tr("ASTRAL_CAUSE_FOUND_DETAIL"),
        ),
        End::NotTogether => {
            super::host::toast(tr("ASTRAL_CAUSE_GONE"), tr("ASTRAL_CAUSE_GONE_DETAIL"));
        }
        End::AlsoWithoutAddons => say(
            tr("ASTRAL_CAUSE_NO_ADDON").into(),
            tr("ASTRAL_CAUSE_NO_ADDON_DETAIL").into(),
        ),
        End::NoSingleAddon => say(
            tr("ASTRAL_CAUSE_NO_SINGLE").into(),
            tr("ASTRAL_CAUSE_NO_SINGLE_DETAIL").into(),
        ),
    }
}

/// Says what this launch tests, or how the search ended. False when there is nothing to say.
pub(super) fn explain_launch() -> bool {
    let (launches, ended) = {
        let mut current = current();
        let launches = current.search.as_ref().map(Search::launches);

        (launches, current.ended.take())
    };

    if let Some(end) = ended {
        crate::support::executor::after(recovery::SETTLE, move || announce(&end));
        return true;
    }

    let Some(launches) = launches else {
        return false;
    };

    crate::support::executor::after(recovery::SETTLE, move || {
        let question = Question {
            title: tr("ASTRAL_CAUSE_TESTING_TITLE").into(),
            message: tr_with("ASTRAL_CAUSE_TESTING", &[("number", launches.to_string())]),
            confirm: tr("ASTRAL_CAUSE_STOP").into(),
            cancel: tr("ASTRAL_CAUSE_GO_ON").into(),
            ..Question::default()
        };

        super::questions::ask_to(&question, || stop(End::NoSingleAddon));
    });

    true
}

fn suspects() -> Vec<Suspect> {
    lua_host::enabled_with_needs()
        .into_iter()
        .map(|(id, needs)| Suspect { id, needs })
        .collect()
}

/// The question that offers a search after repeated crashes, when more than one addon could cause them.
pub(super) fn offer(failures: core::ffi::c_int) -> Option<Question> {
    let count = suspects().len();

    (count >= FEWEST_SUSPECTS).then(|| Question {
        title: tr("ASTRAL_RECOVERY_TITLE").into(),
        message: tr_with(
            "ASTRAL_CAUSE_OFFER",
            &[
                ("count", failures.to_string()),
                ("launches", most_launches(count).to_string()),
            ],
        ),
        confirm: tr("ASTRAL_CAUSE_FIND").into(),
        cancel: tr("ASTRAL_RECOVERY_KEEP_PAUSED").into(),
        ..Question::default()
    })
}

/// Starts a search in a launch that runs without addons. It goes on once this launch turned out healthy.
pub fn begin() {
    let Some(state) = state().filter(|_| recovery::paused_at_start()) else {
        return;
    };

    let search = Search::new(suspects());

    if !save(state, &search) {
        super::host::log("Failed to save the search for the addon that crashes Discord");
        return;
    }

    current().search = Some(search);

    if READY.load(Ordering::Acquire) {
        note_healthy();
    }
}

fn finish(end: &End) {
    current().search = None;

    if let End::Named(cause) = end
        && lua_host::turn_off_after_crash(cause)
    {
        crate::plugins::crash_holds::hold(cause);
        crate::settings::store::flush();
    }

    if let Some(state) = state() {
        forget(state);
    }

    lua_host::run_only(None);
}

/// Ends a search without an answer. Addons stay off for the rest of this launch.
fn stop(end: End) {
    if !searching() {
        return;
    }

    finish(&end);
    recovery::pause_here();
}

/// Ends a search because the person turned addons back on or off themself.
pub fn give_up() {
    if searching() {
        finish(&End::NoSingleAddon);
    }
}

/// Records that this launch stayed open on screen. True while a search runs, which keeps recent updates undecided.
pub(super) fn note_healthy() -> bool {
    if !super::visibility::visible() {
        return searching();
    }

    READY.store(true, Ordering::Release);

    let answered = {
        let mut current = current();

        let Some(search) = current.search.as_mut() else {
            return false;
        };

        if search.healthy() {
            return true;
        }

        search.note_healthy();
        search.clone()
    };

    match answered.clone().answered(false) {
        Step::Next(_) => {
            if state().is_some_and(|state| save(state, &answered)) {
                ask_to_go_on();
            } else {
                stop(End::NoSingleAddon);
            }

            true
        }
        Step::Ended(End::NoSingleAddon) => {
            stop(End::NoSingleAddon);
            announce(&End::NoSingleAddon);

            true
        }
        Step::Ended(end) => {
            finish(&end);
            announce(&end);

            false
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use super::*;
    use crate::diagnostics::launch_guard::{self, Build, Start};

    const PLANTED: &str = "addon-5";
    const ADDONS: usize = 8;

    fn build() -> Build {
        Build {
            astral: "1".into(),
            discord: "300".into(),
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("astral-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let suspects = (0..ADDONS)
            .map(|index| Suspect {
                id: format!("addon-{index}"),
                needs: Vec::new(),
            })
            .collect();
        assert!(save(&root, &Search::new(suspects)));

        root
    }

    fn failed(root: &Path) -> bool {
        match launch_guard::open(root, &build()) {
            Start::WithAstral(opening) => opening.verdict.failed,
            Start::WithoutAstral => panic!("astral stood aside during a search"),
        }
    }

    fn end_launch(root: &Path, running: &BTreeSet<String>) {
        if running.contains(PLANTED) {
            return;
        }

        launch_guard::succeeded(root);
        let mut search = read(root).unwrap();
        search.note_healthy();
        assert!(save(root, &search));
    }

    fn found(root: &Path) -> End {
        for _ in 0..20 {
            open(root, failed(root));

            if let Some(end) = current().ended.take() {
                return end;
            }

            let search = read(root).unwrap();

            if search.stage() == Stage::WithoutTheCause {
                assert!(!search.running().contains(PLANTED));
                assert_eq!(search.running().len(), ADDONS - 1);
                return search.answered(false).ended().unwrap();
            }

            end_launch(root, &search.running());
        }

        panic!("the search went on");
    }

    #[test]
    fn a_search_reads_its_answers_from_the_launch_guard() {
        let root = scratch("cause-guard");
        assert_eq!(found(&root), End::Named(PLANTED.into()));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_kill_between_the_guard_and_the_search_loses_no_answer() {
        let root = scratch("cause-kill");

        for _ in 0..4 {
            open(&root, failed(&root));
            let running = read(&root).unwrap().running();
            end_launch(&root, &running);
            let crashed = failed(&root);
            count_failures_from(&root, 0);
            assert_eq!(crashed, running.contains(PLANTED));
            assert!(failed(&root) || !crashed);
        }

        assert_eq!(found(&root), End::Named(PLANTED.into()));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_search_that_fails_leaves_the_launch_in_recovery() {
        let root = scratch("cause-fails");
        launch_guard::open(&root, &build());
        assert_eq!(open(&root, true), Launch::WithoutAddons);
        assert_eq!(current().ended.take(), Some(End::AlsoWithoutAddons));
        assert!(read(&root).is_none());
        assert_eq!(open(&root, true), Launch::Ordinary);
        std::fs::remove_dir_all(root).unwrap();
    }
}
