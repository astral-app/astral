//! What sync stores, for the phone that writes it and the service that keeps it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const KINDS: [&str; 6] = [
    "plugins",
    "themes",
    "icon-packs",
    "emoji-packs",
    "font-packs",
    "sound-packs",
];

pub const CORE_BUCKET: &str = "astral";
pub const LOCAL_BUCKET_PREFIX: &str = "astral::";

/// Settings of astral itself that never leave the device.
pub const DEVICE_KEYS: [&str; 15] = [
    "safe-mode",
    "developer-mode",
    "keep-screen",
    "staff-devtools",
    "fps-overlay",
    "dev-pairing-code",
    "catalog",
    "catalog-refreshed-at",
    "update-notice",
    "restored",
    "reset",
    "enabledPlugin",
    "changelog-seen",
    "star-prompt-shown",
    "crash-reports",
];

/// Settings that travel as the applied addon of a kind, so they never sync as plain settings too.
pub const APPLIED_KEYS: [&str; 6] = [
    "icon",
    "theme",
    "icon-pack",
    "emoji-pack",
    "font-pack",
    SOUND_PACK_KEY,
];

const SOUND_PACK_KEY: &str = "sound-pack";

pub const URL_MAX_LENGTH: usize = 2048;
pub const MAX_INSTALLS: usize = 500;
pub const SETTINGS_MAX_DEPTH: usize = 8;
pub const MAX_STORE_BYTES: usize = 64 * 1024;
pub const MAX_DOCUMENT_BYTES: usize = 512 * 1024;
pub const MAX_STORAGE_STORE_BYTES: usize = 128 * 1024;
pub const MAX_STORAGE_BYTES: usize = 256 * 1024;

pub type Bucket = Map<String, Value>;
pub type Stores = BTreeMap<String, Bucket>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Install {
    pub id: String,
    pub url: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct KindDocument {
    #[serde(default)]
    pub installs: Vec<Install>,
    #[serde(default)]
    pub applied: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Document {
    #[serde(default)]
    pub addons: BTreeMap<String, KindDocument>,
    #[serde(default)]
    pub settings: BTreeMap<String, Bucket>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage: Option<Stores>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub revision: u64,
    pub updated_at: Option<String>,
    #[serde(default)]
    pub document: Document,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Put {
    pub revision: u64,
    pub document: Document,
}

impl Document {
    pub fn empty() -> Document {
        Document {
            addons: KINDS
                .iter()
                .map(|kind| ((*kind).to_owned(), KindDocument::default()))
                .collect(),
            settings: BTreeMap::new(),
            storage: None,
        }
    }

    pub fn kind(&self, kind: &str) -> KindDocument {
        self.addons.get(kind).cloned().unwrap_or_default()
    }

    pub fn kind_mut(&mut self, kind: &str) -> &mut KindDocument {
        self.addons.entry(kind.to_owned()).or_default()
    }
}

/// Whether a phone keeps one of astral's own settings out of what it syncs.
pub fn stays_on_device(key: &str) -> bool {
    DEVICE_KEYS.contains(&key) || APPLIED_KEYS.contains(&key)
}

/// Whether the service refuses to store a setting. It keeps the sound pack for versions that still sync it
/// as a plain setting, since those would read its loss as the user going back to Discord's sounds.
pub fn is_refused(key: &str) -> bool {
    stays_on_device(key) && key != SOUND_PACK_KEY
}
