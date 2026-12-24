use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use serde::Deserialize;
use serde_json::Value;

use super::{account, api};
use crate::app::links;
use crate::settings::pages::linked_installed;

const PATH: &str = "/v1/account/installs";
const LOOK_AGAIN_MS: u64 = 30_000;

static LOOKED_AT: AtomicU64 = AtomicU64::new(0);
static ASKED: Mutex<BTreeSet<SentInstall>> = Mutex::new(BTreeSet::new());

/// An addon its owner sent here from the website.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub struct SentInstall {
    pub kind: String,
    pub id: String,
    pub sent_at: i64,
}

pub fn read(answer: &Value) -> Vec<SentInstall> {
    answer["installs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|sent| serde_json::from_value::<SentInstall>(sent.clone()).ok())
        .filter(|sent| links::is_kind(&sent.kind))
        .collect()
}

fn not_asked_yet(sent: Vec<SentInstall>) -> Vec<SentInstall> {
    let asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);

    sent.into_iter()
        .filter(|install| !asked.contains(install))
        .collect()
}

pub fn remember_asked(sent: &[SentInstall]) {
    ASKED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .extend(sent.iter().cloned());
}

/// Takes answered addons off the list, so no phone of this account asks about them again.
pub fn settle(kind: &str, id: &str) {
    if let Err(error) = api::authenticated("DELETE", &format!("{PATH}/{kind}/{id}"), None) {
        crate::app::host::log(&format!(
            "Failed to settle the sent addon {id}: {}",
            error.message
        ));
    }
}

fn look() {
    let answer = match api::authenticated("GET", PATH, None) {
        Ok(answer) => answer,
        Err(error) => {
            crate::app::developer_log(&format!(
                "Failed to look for sent addons: {}",
                error.message
            ));
            return;
        }
    };

    let (installed, missing): (Vec<_>, Vec<_>) = not_asked_yet(read(&answer))
        .into_iter()
        .partition(|sent| linked_installed(&sent.kind, &sent.id));

    for sent in installed {
        settle(&sent.kind, &sent.id);
    }

    if !missing.is_empty() {
        links::prompt_sent(&missing);
    }
}

pub fn foreground() {
    if account::current().is_none() {
        return;
    }

    let now = crate::support::bridge::epoch_ms() as u64;

    if now.saturating_sub(LOOKED_AT.load(Ordering::Acquire)) < LOOK_AGAIN_MS {
        return;
    }

    LOOKED_AT.store(now, Ordering::Release);
    crate::support::executor::spawn(look);
}
