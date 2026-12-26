use crate::support::question::Question;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::lua::host::platform_call::Call;
use crate::support::translations::tr;

const RELEASES: &str = "https://github.com/astral-app/astral/releases/latest";
const SETTLE: Duration = Duration::from_millis(1500);

static TOLD: AtomicBool = AtomicBool::new(false);

pub fn refused() {
    if TOLD.swap(true, Ordering::AcqRel) {
        return;
    }

    crate::support::executor::after(SETTLE, || {
        let question = Question {
            title: tr("ASTRAL_CLASSIC_CLIENT_TITLE").into(),
            message: tr("ASTRAL_CLASSIC_CLIENT_MESSAGE").into(),
            confirm: tr("ASTRAL_CLASSIC_CLIENT_RELEASES").into(),
            cancel: tr("ASTRAL_CLASSIC_CLIENT_CLOSE").into(),
            ..Question::default()
        };
        super::questions::ask_to(&question, open_releases);
    });
}

fn open_releases() {
    crate::lua::host::platform_flag(Call::OpenUrl { url: RELEASES });
}
