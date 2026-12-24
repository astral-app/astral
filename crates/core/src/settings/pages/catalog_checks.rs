use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::json;

use super::{
    CATALOG_REFRESH_SECONDS, capable, catalog_refreshed, host_text, host_with,
    last_catalog_refresh, rebuild, store_setting,
};

use crate::support::host_callback::Changed;

const FIRST_RETRY_SECONDS: i64 = 60;

#[derive(Clone, Copy)]
struct Failed {
    at: i64,
    times: u32,
}

static FAILED: Mutex<Option<Failed>> = Mutex::new(None);

fn with_failed<T>(work: impl FnOnce(&mut Option<Failed>) -> T) -> T {
    work(&mut FAILED.lock().unwrap_or_else(PoisonError::into_inner))
}

/// How long to wait after checks that failed in a row, doubling up to the time between ordinary checks.
#[optimize(size)]
pub fn catalog_retry_delay(failures: u32) -> i64 {
    2_i64
        .checked_pow(failures.saturating_sub(1))
        .and_then(|factor| factor.checked_mul(FIRST_RETRY_SECONDS))
        .map_or(CATALOG_REFRESH_SECONDS, |delay| {
            delay.min(CATALOG_REFRESH_SECONDS)
        })
}

#[optimize(size)]
pub fn catalog_refresh_due(now: i64, last: i64) -> bool {
    last <= 0 || now < last || now - last >= CATALOG_REFRESH_SECONDS
}

#[optimize(size)]
fn check_due(now: i64) -> bool {
    if host_text("catalogState") == "loading" {
        return false;
    }

    match with_failed(|failed| *failed) {
        Some(failed) => now < failed.at || now - failed.at >= catalog_retry_delay(failed.times),
        None => catalog_refresh_due(now, last_catalog_refresh()),
    }
}

#[optimize(size)]
fn retry_later(now: i64, changed: &Changed) {
    let times = with_failed(|failed| {
        let times = failed.map_or(0, |failed| failed.times).saturating_add(1);
        *failed = Some(Failed { at: now, times });

        times
    });

    let changed = changed.clone();
    let delay = Duration::from_secs(catalog_retry_delay(times).unsigned_abs());
    crate::support::executor::after(delay, move || {
        refresh_catalog_if_due(crate::support::bridge::epoch_ms() / 1000, false, changed);
    });
}

#[optimize(size)]
fn record_check(now: i64, changed: &Changed) {
    if host_text("catalogError").is_empty() {
        with_failed(|failed| *failed = None);
        store_setting("catalog-refreshed-at", json!(now));
    } else {
        retry_later(now, changed);
    }
}

#[optimize(size)]
pub fn refresh_catalog_if_due(now: i64, force: bool, changed: Changed) -> bool {
    rebuild::remove_leftovers();

    if !capable("refreshCatalog") || (!force && !check_due(now)) {
        return false;
    }

    let recorded = AtomicBool::new(false);
    host_with(
        "refreshCatalog",
        &json!([]),
        Arc::new(move || {
            if host_text("catalogState") != "loading" && !recorded.swap(true, Ordering::AcqRel) {
                record_check(now, &changed);
            }

            catalog_refreshed(&changed);
        }),
    );

    true
}
