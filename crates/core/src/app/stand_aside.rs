use std::path::Path;
use std::sync::{Mutex, PoisonError};

use crate::diagnostics::exit_record;
use crate::diagnostics::launch_guard::{self, Build, Opening, Start};
use crate::support::question::Question;
use crate::support::translations::{choose, tr};

static OPENING: Mutex<Option<Opening>> = Mutex::new(None);

/// Counts the launch before anything optional of astral runs. False means that Discord must open without astral.
pub fn may_start(state: &str, build: &Build) -> bool {
    match launch_guard::open(Path::new(state), build) {
        Start::WithAstral(opening) => {
            OPENING
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .replace(opening);
            true
        }
        Start::WithoutAstral => false,
    }
}

pub(super) fn opening(state: &Path, build: &Build) -> Opening {
    let counted = OPENING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();

    counted.unwrap_or_else(|| {
        let previous = exit_record::take(state);
        let verdict = launch_guard::begin(state, previous.kind, build);

        Opening { previous, verdict }
    })
}

/// The question a launch without astral asks, in the first of these languages that astral speaks.
pub fn question(languages: &[String]) -> Question {
    choose(languages);

    Question {
        title: tr("ASTRAL_ASIDE_TITLE").into(),
        message: tr("ASTRAL_ASIDE_MESSAGE").into(),
        confirm: tr("ASTRAL_ASIDE_TRY_AGAIN").into(),
        cancel: tr("ASTRAL_ASIDE_KEEP_OFF").into(),
        ..Question::default()
    }
}

pub fn try_again(state: &str) -> bool {
    launch_guard::try_again(Path::new(state))
}
