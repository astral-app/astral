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
        lua_host::pause();
        super::refresh_settings();
        prompt_safe_start();
    });
}

pub fn prompt_recovery() {
    prompt(tr_with(
        "ASTRAL_LAUNCH_RECOVERY",
        &[(
            "count",
            crate::diagnostics::launch_guard::RECOVERY_AFTER.to_string(),
        )],
    ));
}

pub fn prompt_safe_start() {
    let message = match *safe_start() {
        Some(Reason::Shortcut) => tr("ASTRAL_SAFE_START_SHORTCUT"),
        _ => tr("ASTRAL_SAFE_START"),
    };

    prompt(message.to_owned());
}

fn prompt(message: String) {
    crate::support::executor::after(SETTLE, move || {
        let question = Question {
            title: tr("ASTRAL_RECOVERY_TITLE").into(),
            message,
            confirm: tr("ASTRAL_RECOVERY_RESUME").into(),
            cancel: tr("ASTRAL_RECOVERY_KEEP_PAUSED").into(),
            ..Question::default()
        };
        super::questions::ask_to(&question, resume);
    });
}

/// Whether this start left addons off, after crashes or because the person asked for it.
pub fn paused_at_start() -> bool {
    safe_starting() || app().is_some_and(super::state::App::recovering)
}

pub fn resume() {
    let safe_started = safe_start().take().is_some();

    if app().is_some_and(|current| current.end_recovery()) || safe_started {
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
    crate::support::executor::after(SETTLE, move || {
        super::host::toast(&message, &names);
    });
}
