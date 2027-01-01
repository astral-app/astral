//! Turns the lock on synced data on and off, and takes the key over from another device.

use serde_json::{Value, json};

use astral_sync_format::{Put, SEALED_QUERY, State};

use super::api::{self, ApiError};
use super::sealing::{self, Key, Refusal};
use super::{BUCKET, account, local};
use crate::app::host;
use crate::support::translations::tr;

const PATH: &str = "/v1/sync";
const NO_KEY: &str = "lockedElsewhere";
const UNLOCKED: &str = "unlockedElsewhere";

fn unreadable() -> ApiError {
    ApiError::local("the astral cloud sent an unreadable document")
}

fn parsed(body: Value) -> Result<State, ApiError> {
    serde_json::from_value(body).map_err(|_| unreadable())
}

fn put(put: &Put) -> Result<State, ApiError> {
    parsed(api::authenticated("PUT", PATH, Some(&json!(put)))?)
}

fn fetch_stored() -> Result<State, ApiError> {
    let path = format!("{PATH}?{SEALED_QUERY}=1");

    parsed(api::authenticated("GET", &path, None)?)
}

fn account_id() -> Result<String, ApiError> {
    account::current()
        .map(|account| account.id)
        .ok_or_else(|| ApiError::local("signed out"))
}

/// The key this device locks the signed-in account's data with.
pub fn key() -> Option<Key> {
    sealing::kept(&account_id().ok()?)
}

/// Whether the data is locked with a key this device does not have.
pub fn needs_key() -> bool {
    local::flag(BUCKET, NO_KEY)
}

/// Whether another device stored readable data again although this one has a key.
pub fn was_unlocked_elsewhere() -> bool {
    local::flag(BUCKET, UNLOCKED)
}

fn remember(refusal: Option<&Refusal>) {
    let missing = matches!(refusal, Some(Refusal::NoKey | Refusal::WrongKey));
    let unlocked = matches!(refusal, Some(Refusal::NotSealed));
    local::put(BUCKET, NO_KEY, missing.then(|| json!(true)));
    local::put(BUCKET, UNLOCKED, unlocked.then(|| json!(true)));
}

pub fn forget_refusal() {
    remember(None);
}

fn explained(refusal: &Refusal) -> ApiError {
    ApiError::local(tr(match refusal {
        Refusal::NoKey | Refusal::WrongKey => "ASTRAL_SYNC_LOCK_NEEDS_KEY_DESC",
        Refusal::NotSealed => "ASTRAL_SYNC_LOCK_UNLOCKED_ELSEWHERE",
        Refusal::TooNew => "ASTRAL_SYNC_LOCK_TOO_NEW",
    }))
}

pub(super) fn fetch() -> Result<State, ApiError> {
    let account = account_id()?;
    let read = sealing::read(fetch_stored()?, &account, sealing::kept(&account).as_ref());
    remember(read.as_ref().err());

    read.map_err(|refusal| explained(&refusal))
}

pub(super) fn save(
    remote: &State,
    document: &astral_sync_format::Document,
    restart: bool,
) -> Result<State, ApiError> {
    save_over(remote, document, restart, false)
}

fn save_over(
    remote: &State,
    document: &astral_sync_format::Document,
    restart: bool,
    keep_copy: bool,
) -> Result<State, ApiError> {
    let account = account_id()?;

    if let Some(key) = sealing::kept(&account) {
        return save_sealed(remote, document, (restart, keep_copy), &account, &key);
    }

    put(&Put {
        revision: remote.revision,
        document: document.clone(),
        restart,
        sealed: None,
        unseal: false,
        keep_copy,
    })
}

fn save_sealed(
    remote: &State,
    document: &astral_sync_format::Document,
    (restart, keep_copy): (bool, bool),
    account: &str,
    key: &Key,
) -> Result<State, ApiError> {
    let (sealed, expected) = sealing::write(remote, document, account, key)
        .map_err(|message| ApiError::local(&message))?;
    let answer = put(&Put {
        restart,
        keep_copy,
        ..sealed
    })?;

    if answer.revision != expected.revision {
        return Err(unreadable());
    }

    Ok(State {
        updated_at: answer.updated_at,
        ..expected
    })
}

/// Makes an earlier copy the cloud's data again, as a new revision, and keeps a copy of what it replaces.
pub(super) fn go_back_to(revision: u64) -> Result<(), ApiError> {
    let account = account_id()?;
    let path = format!("{PATH}/copies/{revision}");
    let copy = parsed(api::authenticated("GET", &path, None)?)?;
    let copy = sealing::read(copy, &account, sealing::kept(&account).as_ref())
        .map_err(|refusal| explained(&refusal))?;

    once_more(|| save_over(&fetch()?, &copy.document, false, true)).map(|_| ())
}

fn once_more<T>(attempt: impl Fn() -> Result<T, ApiError>) -> Result<T, ApiError> {
    attempt().or_else(|error| {
        if error.is_conflict() {
            attempt()
        } else {
            Err(error)
        }
    })
}

fn seal_cloud(account: &str, key: &Key) -> Result<(), ApiError> {
    let stored = sealing::read(fetch_stored()?, account, None).map_err(|refusal| {
        remember(Some(&refusal));
        explained(&refusal)
    })?;

    if stored.revision > 0 {
        save_sealed(&stored, &stored.document, (false, false), account, key)?;
    }

    Ok(())
}

fn unseal_cloud(account: &str, key: &Key) -> Result<(), ApiError> {
    let stored = match sealing::read(fetch_stored()?, account, Some(key)) {
        Ok(stored) => stored,
        Err(Refusal::NotSealed) => return Ok(()),
        Err(refusal) => return Err(explained(&refusal)),
    };

    if stored.revision > 0 {
        put(&Put {
            revision: stored.revision,
            document: stored.document,
            restart: false,
            sealed: None,
            unseal: true,
            keep_copy: false,
        })?;
    }

    Ok(())
}

fn settle(outcome: Result<(), ApiError>, done: &'static str) {
    match outcome {
        Ok(()) => {
            remember(None);
            host::toast(tr(done), "");
        }
        Err(error) => {
            host::log(&format!(
                "Failed to change the lock on the synced data: {}",
                error.message
            ));
            host::toast(tr("ASTRAL_SYNC_LOCK_FAILED"), &error.message);
        }
    }

    crate::app::refresh_settings();
}

/// Settles a failed lock by what the cloud holds, since an upload can arrive while its answer gets lost. The key goes
/// only when the cloud's data is known not to need it.
fn settle_key(account: &str, key: &Key, error: ApiError) -> Result<(), ApiError> {
    let Ok(stored) = fetch_stored() else {
        return Err(error);
    };

    if sealing::is_locked_with(stored, account, key) {
        return Ok(());
    }

    sealing::forget(account);

    Err(error)
}

/// Locks the cloud's data.
pub fn turn_on(key: Key) {
    crate::support::executor::spawn(move || {
        let _held = super::hold();
        let outcome = account_id().and_then(|account| {
            sealing::keep(&account, &key)?;
            once_more(|| seal_cloud(&account, &key))
                .or_else(|error| settle_key(&account, &key, error))
        });
        settle(outcome, "ASTRAL_SYNC_LOCK_TURNED_ON");
    });
}

pub fn turn_off() {
    crate::support::executor::spawn(|| {
        let held = super::hold();
        let outcome = account_id().and_then(|account| {
            let key = sealing::kept(&account).ok_or_else(|| explained(&Refusal::NoKey))?;
            once_more(|| unseal_cloud(&account, &key))?;
            sealing::forget(&account);

            Ok(())
        });
        let turned_off = outcome.is_ok();
        settle(outcome, "ASTRAL_SYNC_LOCK_TURNED_OFF");
        drop(held);

        if turned_off && super::is_enabled() {
            super::now(None);
        }
    });
}

fn accept(key: &Key) -> Result<(), ApiError> {
    let account = account_id()?;

    match sealing::read(fetch_stored()?, &account, Some(key)) {
        Ok(stored) if stored.revision > 0 => sealing::keep(&account, key),
        Ok(_) | Err(Refusal::NotSealed) => {
            Err(ApiError::local(tr("ASTRAL_SYNC_LOCK_NOTHING_LOCKED")))
        }
        Err(Refusal::WrongKey) => Err(ApiError::local(tr("ASTRAL_SYNC_LOCK_OTHER_ACCOUNT"))),
        Err(refusal) => Err(explained(&refusal)),
    }
}

/// Takes a recovery code from the user or a scanned link, checks it against the cloud's data and goes on syncing.
pub fn use_code(code: &str) {
    let key = Key::parse(code);
    crate::support::executor::spawn(move || {
        let outcome = key
            .ok_or_else(|| ApiError::local(tr("ASTRAL_SYNC_LOCK_TYPO")))
            .and_then(|key| accept(&key));
        let accepted = outcome.is_ok();
        settle(outcome, "ASTRAL_SYNC_LOCK_OPENED");

        if accepted {
            super::begin();
        }
    });
}
