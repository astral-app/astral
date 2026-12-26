use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use super::repositories::fingerprint;
use crate::support::files::{read_saved, write_atomically};

pub const UNSIGNED: &str = "unsigned";
const FILE: &str = "plugin-signers.toml";
const OLDER_FILE: &str = "plugin-signers.json";
const PLUGINS: &str = "plugins";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    #[serde(default)]
    signer: Option<String>,
    first: String,
}

/// Who signed each installed addon, and who signed it first, which owns a plugin's saved secrets.
#[derive(Default)]
pub struct Signers {
    file: Option<PathBuf>,
    known: BTreeMap<String, Record>,
}

impl Signers {
    pub fn open(state: &Path) -> Signers {
        let file = state.join(FILE);
        let older = state.join(OLDER_FILE);
        let moves = !file.exists();
        let known = if moves {
            std::fs::read(&older)
                .ok()
                .and_then(|contents| serde_json::from_slice(&contents).ok())
                .unwrap_or_default()
        } else {
            read_saved(&file)
        };
        let signers = Signers {
            file: Some(file),
            known,
        };

        if moves && !signers.known.is_empty() && signers.save() {
            let _ = std::fs::remove_file(older);
        }

        signers
    }

    pub fn signer(&self, identifier: &str) -> Option<&str> {
        self.known.get(identifier)?.signer.as_deref()
    }

    pub fn record(&mut self, identifier: &str, signer: &str) {
        if self.signer(identifier) == Some(signer) {
            return;
        }

        self.known
            .entry(identifier.to_owned())
            .or_insert_with(|| Record {
                signer: None,
                first: signer.to_owned(),
            })
            .signer = Some(signer.to_owned());
        self.save();
    }

    pub fn uninstalled(&mut self, identifier: &str) {
        if let Some(record) = self.known.get_mut(identifier) {
            record.signer = None;
            self.save();
        }
    }

    pub fn secret_name(&self, name: &str) -> String {
        let vaulted = name.split_once('/').and_then(|(identifier, key)| {
            let record = self.known.get(identifier)?;
            let signer = record.signer.as_deref()?;

            (signer != record.first).then(|| format!("{identifier}@{}/{key}", fingerprint(signer)))
        });

        vaulted.unwrap_or_else(|| name.to_owned())
    }

    fn save(&self) -> bool {
        self.file.as_ref().is_some_and(|file| {
            toml::to_string(&self.known)
                .is_ok_and(|contents| write_atomically(file, contents.as_bytes()))
        })
    }
}

static SIGNERS: Mutex<Option<Signers>> = Mutex::new(None);

fn signers() -> MutexGuard<'static, Option<Signers>> {
    SIGNERS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn configure(state: &Path) {
    *signers() = Some(Signers::open(state));
}

pub fn signer(identifier: &str) -> Option<String> {
    signers().as_ref()?.signer(identifier).map(str::to_owned)
}

pub fn record(identifier: &str, signer: &str) {
    signers().get_or_insert_default().record(identifier, signer);
}

pub fn uninstalled(identifier: &str) {
    if let Some(signers) = signers().as_mut() {
        signers.uninstalled(identifier);
    }
}

pub fn secret_name(name: &str) -> String {
    signers()
        .as_ref()
        .map_or_else(|| name.to_owned(), |signers| signers.secret_name(name))
}

/// Picks the key a plugin runs under: astral's own, the one it was installed with, or on first sight any trusted one.
pub fn accepted<'a>(
    pinned: Option<&str>,
    official: &'a str,
    trusted: &'a [String],
    verified_by: impl Fn(&str) -> bool,
) -> Option<&'a str> {
    std::iter::once(official)
        .chain(
            trusted
                .iter()
                .map(String::as_str)
                .filter(|key| pinned.is_none_or(|pinned| pinned == *key)),
        )
        .find(|key| verified_by(key))
}

/// The name an addon's signer is kept under: a plugin's id, or the folder and id of any other kind.
pub fn addon_name(folder: &str, identifier: &str) -> String {
    if folder == PLUGINS {
        identifier.to_owned()
    } else {
        format!("{folder}/{identifier}")
    }
}

/// Whether installing a package from this signer takes an installed addon over from another one.
pub fn takes_over(identifier: &str, signer_key: &str) -> bool {
    signer(identifier).is_some_and(|current| current != signer_key)
}

/// Records a new signer. One that takes a plugin over gets none of its saved data or permissions.
pub fn installed(root: &Path, identifier: &str, signer_key: &str) {
    let taken_over = takes_over(identifier, signer_key);
    record(identifier, signer_key);

    if taken_over {
        super::rollback::settle_one(root, identifier);
        crate::lua::host::api::remove_storage(identifier);
        crate::lua::host::permission_prompt::revoke(identifier);
        crate::app::cloud::keep_storage_here(identifier);
    }
}

pub fn label(signer_key: &str) -> String {
    if signer_key == UNSIGNED {
        return crate::support::translations::tr("ASTRAL_SIGNER_NOBODY").to_owned();
    }

    if signer_key == crate::app::state::signing_key() {
        return "astral".to_owned();
    }

    super::repositories::trusted()
        .into_iter()
        .find(|repository| repository.key == signer_key)
        .map_or_else(
            || super::repositories::key_label(signer_key),
            |repository| repository.name,
        )
}

pub fn takeover_warning(name: &str, addon: &str, signer_key: &str) -> Option<String> {
    let current = signer(addon).filter(|current| current != signer_key)?;

    let text = if addon.contains('/') {
        "ASTRAL_SIGNER_CHANGED_LOOK"
    } else {
        "ASTRAL_SIGNER_CHANGED"
    };

    Some(crate::support::translations::tr_with(
        text,
        &[("name", name.to_owned()), ("signer", label(&current))],
    ))
}

pub fn unsigned_reason(identifier: &str) -> Option<String> {
    let signer = signer(identifier)?;
    let known = signer == UNSIGNED
        || signer == crate::app::state::signing_key()
        || super::repositories::trusted_keys().contains(&signer);

    (!known)
        .then(|| crate::support::translations::tr("ASTRAL_PLUGIN_REPOSITORY_REMOVED").to_owned())
}
