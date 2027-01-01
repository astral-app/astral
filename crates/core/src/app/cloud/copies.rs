use std::sync::{Mutex, MutexGuard, PoisonError};

use astral_sync_format::{EarlierCopies, EarlierCopy};
use serde_json::Value;

use super::Strategy;
use super::api::{self, ApiError};
use super::lock;
use crate::app::host;
use crate::support::translations::tr;

const PATH: &str = "/v1/sync/copies";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Copies {
    #[default]
    Unknown,
    Loading,
    Failed(String),
    Listed(Vec<EarlierCopy>),
}

static COPIES: Mutex<Copies> = Mutex::new(Copies::Unknown);

fn held() -> MutexGuard<'static, Copies> {
    COPIES.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn current() -> Copies {
    held().clone()
}

pub fn forget() {
    *held() = Copies::Unknown;
}

pub fn read(answer: Result<Value, ApiError>) -> Copies {
    let listed = answer.and_then(|answer| {
        serde_json::from_value::<EarlierCopies>(answer)
            .map_err(|_| ApiError::local("the astral cloud sent an unreadable list of copies"))
    });

    match listed {
        Ok(answer) => Copies::Listed(answer.copies),
        Err(error) => Copies::Failed(error.message),
    }
}

pub fn load() {
    *held() = Copies::Loading;
    crate::support::executor::spawn(|| {
        let copies = read(api::authenticated("GET", PATH, None));

        if let Copies::Failed(message) = &copies {
            host::log(&format!("Failed to list the earlier cloud data: {message}"));
        }

        *held() = copies;
        crate::app::refresh_settings();
    });
}

/// Puts an earlier copy back into the cloud and applies it here.
pub fn go_back_to(revision: u64) {
    crate::support::executor::spawn(move || {
        let outcome = {
            let _held = super::hold();

            lock::go_back_to(revision)
        };
        forget();

        match outcome {
            Ok(()) => {
                if super::now(Some(Strategy::Pull)) {
                    host::toast(tr("ASTRAL_CLOUD_COPY_RESTORED"), "");
                }
            }
            Err(error) => {
                host::log(&format!(
                    "Failed to go back to the cloud data {revision}: {}",
                    error.message
                ));
                host::toast(tr("ASTRAL_CLOUD_COPY_FAILED"), &error.message);
            }
        }

        crate::app::refresh_settings();
    });
}
