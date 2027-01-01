use crate::support::question::Question;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::state::app;
use crate::lua::host as lua_host;
use crate::support::translations::{tr, tr_with};

const SETTLE: Duration = Duration::from_millis(1500);

static SAFE_START: Mutex<Option<Reason>> = Mutex::new(None);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    VolumeDown,
    Shortcut,
}

fn safe_start() -> MutexGuard<'static, Option<Reason>> {
    SAFE_START.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn safe_starting() -> bool {
    safe_start().is_some()
}

pub fn request_safe_start(reason: Reason) {
    if safe_start().replace(reason).is_some() || !super::started() {
        return;
    }

    crate::support::executor::spawn(|| {
        super::cause_search::give_up();
        lua_host::pause();
        super::refresh_settings();
        prompt_safe_start();
    });
}

/// Runs `work` shortly after the start, once somebody can see Discord. A start in the background shows nothing.
pub(super) fn once_seen(work: impl FnOnce() + Send + 'static) {
    crate::support::executor::after(SETTLE, move || super::visibility::when_visible(work));
}

pub fn prompt_recovery(failures: core::ffi::c_int) {
    once_seen(move || match super::cause_search::offer(failures) {
        Some(question) => super::questions::ask_to(&question, super::cause_search::begin),
        None => ask_to_resume(tr_with(
            "ASTRAL_LAUNCH_RECOVERY",
            &[("count", failures.to_string())],
        )),
    });
}

pub fn prompt_safe_start() {
    let message = match *safe_start() {
        Some(Reason::Shortcut) => tr("ASTRAL_SAFE_START_SHORTCUT"),
        _ => tr("ASTRAL_SAFE_START"),
    };

    prompt(message.to_owned());
}

fn prompt(message: String) {
    once_seen(move || ask_to_resume(message));
}

fn ask_to_resume(message: String) {
    let question = Question {
        title: tr("ASTRAL_RECOVERY_TITLE").into(),
        message,
        confirm: tr("ASTRAL_RECOVERY_RESUME").into(),
        cancel: tr("ASTRAL_RECOVERY_KEEP_PAUSED").into(),
        ..Question::default()
    };

    super::questions::ask_to(&question, resume);
}

/// Turns every addon off for the rest of this launch.
pub(super) fn pause_here() {
    if let Some(current) = app() {
        current.enter_recovery();
        lua_host::pause();
        super::refresh_settings();
    }
}

/// Whether this start left addons off, after crashes or because the person asked for it.
pub fn paused_at_start() -> bool {
    safe_starting() || app().is_some_and(super::state::App::recovering)
}

pub fn resume() {
    let safe_started = safe_start().take().is_some();
    let searched = super::cause_search::searching();
    super::cause_search::give_up();

    if app().is_some_and(|current| current.end_recovery()) || safe_started || searched {
        lua_host::resume();
        super::refresh_settings();
    }
}

pub fn announce_roll_back(failures: core::ffi::c_int, plugins: &[String]) {
    let message = tr_with(
        "ASTRAL_LAUNCH_ROLLED_BACK",
        &[("count", failures.to_string())],
    );
    crate::support::log::log(
        crate::support::log::WARNING,
        "default",
        &format!(
            "Rolled back plugin updates after failed launches: {}",
            plugins.join(", ")
        ),
    );
    let names = plugins.join(", ");
    once_seen(move || {
        super::host::toast(&message, &names);
    });
}

pub(super) fn addon_name(identifier: &str) -> String {
    lua_host::find(identifier).map_or_else(
        || identifier.to_owned(),
        |plugin| unsafe { (*plugin).package.name.clone() },
    )
}

/// Tells about addons whose saved data went back with their version, and offers the newer data.
pub fn offer_newer_data(plugins: Vec<String>) {
    crate::support::executor::after(SETTLE, move || {
        let names: Vec<String> = plugins.iter().map(|plugin| addon_name(plugin)).collect();

        let question = Question {
            title: tr("ASTRAL_OLDER_DATA_TITLE").into(),
            message: tr_with("ASTRAL_OLDER_DATA_MESSAGE", &[("names", names.join(", "))]),
            confirm: tr("ASTRAL_USE_NEWER_DATA").into(),
            cancel: tr("ASTRAL_KEEP_OLDER_DATA").into(),
            ..Question::default()
        };

        super::questions::ask_to(&question, move || {
            for plugin in &plugins {
                crate::settings::pages::use_newer_data(plugin);
            }
        });
    });
}
