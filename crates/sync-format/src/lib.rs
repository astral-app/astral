//! What sync stores, for the phone that writes it and the service that keeps it.
pub mod strip;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const KINDS: [&str; 8] = [
    "plugins",
    "themes",
    "icon-packs",
    "emoji-packs",
    "font-packs",
    "sound-packs",
    "shaders",
    BUNDLES,
];

/// Bundles, whose applied value names the parts in use instead of one addon, since each can be chosen alone.
pub const BUNDLES: &str = "bundles";

pub const CORE_BUCKET: &str = "astral";
pub const LOCAL_BUCKET_PREFIX: &str = "astral::";

/// Settings of astral itself that never leave the device.
pub const DEVICE_KEYS: [&str; 19] = [
    "crash-suspect",
    "safe-mode",
    "developer-mode",
    "keep-screen",
    "staff-devtools",
    "compare-network",
    "fps-overlay",
    "forward-notifications",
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
    "tweak-model",
];

/// Settings that travel as the applied addon of a kind, so they never sync as plain settings too.
pub const APPLIED_KEYS: [&str; 7] = [
    "icon",
    "theme",
    "icon-pack",
    "emoji-pack",
    "font-pack",
    SOUND_PACK_KEY,
    "shader",
];

const SOUND_PACK_KEY: &str = "sound-pack";

pub const URL_MAX_LENGTH: usize = 2048;
pub const MAX_INSTALLS: usize = 500;
pub const SETTINGS_MAX_DEPTH: usize = 8;
pub const MAX_STORE_BYTES: usize = 64 * 1024;
pub const MAX_DOCUMENT_BYTES: usize = 512 * 1024;
pub const MAX_STORAGE_STORE_BYTES: usize = 128 * 1024;
pub const MAX_STORAGE_BYTES: usize = 256 * 1024;
pub const MAX_THEME_BYTES: usize = 64 * 1024;
pub const MAX_THEMES_BYTES: usize = 256 * 1024;
pub const MAX_THEMES: usize = 100;
pub const MAX_SEALED_BYTES: usize = 1_500_000;

/// What a phone adds to the address to say it can open sealed data. Older ones would read it as an empty setup.
pub const SEALED_QUERY: &str = "sealed";

const FIRST_OWN_THEME: &str = "custom";
const OWN_THEME_PREFIXES: [&str; 3] = ["custom-", "css-", "unbound-"];
const MAX_THEME_ID: usize = 128;

pub type Bucket = Map<String, Value>;
pub type Stores = BTreeMap<String, Bucket>;
pub type Themes = BTreeMap<String, Value>;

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub themes: Option<Themes>,
}

/// An older state of the cloud data that its owner can go back to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EarlierCopy {
    pub revision: u64,
    /// When the data was saved, in milliseconds since 1970.
    pub updated_at: i64,
    pub bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EarlierCopies {
    pub copies: Vec<EarlierCopy>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub revision: u64,
    pub updated_at: Option<String>,
    #[serde(default)]
    pub document: Document,
    /// The stores of settings the service did not take, whose copy in the cloud stays as it was.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<String>,
    /// Whether another device deleted the cloud data while this one was signed in.
    #[serde(default, skip_serializing_if = "is_false")]
    pub deleted: bool,
    /// The whole document, locked with a key only its owner's phones have. `document` is empty then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sealed: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Put {
    pub revision: u64,
    /// Left out beside sealed data, so a service too old to know about it refuses instead of storing nothing.
    #[serde(default, skip_serializing_if = "Document::is_missing")]
    pub document: Document,
    /// Whether the user chose to sync again, which another device's deletion does not stop.
    #[serde(default, skip_serializing_if = "is_false")]
    pub restart: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sealed: Option<String>,
    /// Whether the user chose to store readable data again where sealed data is now.
    #[serde(default, skip_serializing_if = "is_false")]
    pub unseal: bool,
    /// Whether to keep a copy of the data this replaces, however new the last copy is.
    #[serde(default, skip_serializing_if = "is_false")]
    pub keep_copy: bool,
}

fn is_false(flag: &bool) -> bool {
    !flag
}

impl Document {
    /// Whether an upload named no document. One that syncs nothing still names every kind of addon.
    pub fn is_missing(&self) -> bool {
        *self == Document::default()
    }

    pub fn empty() -> Document {
        Document {
            addons: KINDS
                .iter()
                .map(|kind| ((*kind).to_owned(), KindDocument::default()))
                .collect(),
            settings: BTreeMap::new(),
            storage: None,
            themes: None,
        }
    }

    pub fn kind(&self, kind: &str) -> KindDocument {
        self.addons.get(kind).cloned().unwrap_or_default()
    }

    pub fn kind_mut(&mut self, kind: &str) -> &mut KindDocument {
        self.addons.entry(kind.to_owned()).or_default()
    }
}

fn depth(value: &Value) -> usize {
    match value {
        Value::Array(items) => 1 + items.iter().map(depth).max().unwrap_or(0),
        Value::Object(entries) => 1 + entries.values().map(depth).max().unwrap_or(0),
        _ => 0,
    }
}

pub fn is_too_deep(value: &Value) -> bool {
    depth(value) > SETTINGS_MAX_DEPTH
}

pub fn byte_length<T: Serialize>(value: &T) -> usize {
    serde_json::to_string(value).map_or(usize::MAX, |text| text.len())
}

/// A store of settings as it can be synced, with the keys whose change was left out of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settled {
    pub store: Bucket,
    pub left_out: BTreeSet<String>,
}

/// Settles what is synced of a store of settings. What is too large or nested too deep keeps the cloud's copy,
/// because other phones would read its absence as deleted.
pub fn settle_store(changed: &Bucket, stored: Option<&Bucket>) -> Settled {
    let nothing = Bucket::new();
    let stored = stored.unwrap_or(&nothing);
    let mut store = changed.clone();

    for (key, _) in changed.iter().filter(|(_, value)| is_too_deep(value)) {
        match stored.get(key) {
            Some(value) => store.insert(key.clone(), value.clone()),
            None => store.remove(key),
        };
    }

    if byte_length(&store) > MAX_STORE_BYTES {
        store.clone_from(stored);
    }

    let left_out = changed
        .keys()
        .chain(store.keys())
        .filter(|key| changed.get(*key) != store.get(*key))
        .cloned()
        .collect();

    Settled { store, left_out }
}

/// The bundle each part in use comes from, read from a value such as `font-pack:campfire,theme:campfire`.
pub fn used_parts(applied: Option<&str>) -> BTreeMap<String, String> {
    applied
        .unwrap_or_default()
        .split(',')
        .filter_map(|used| used.split_once(':'))
        .map(|(part, bundle)| (part.to_owned(), bundle.to_owned()))
        .collect()
}

pub fn applied_parts(parts: &BTreeMap<String, String>) -> Option<String> {
    let listed: Vec<String> = parts
        .iter()
        .map(|(part, bundle)| format!("{part}:{bundle}"))
        .collect();

    (!listed.is_empty()).then(|| listed.join(","))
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

/// Whether a theme was made or imported on a phone, so no catalog can bring it back.
pub fn is_own_theme(id: &str) -> bool {
    let named = id == FIRST_OWN_THEME
        || OWN_THEME_PREFIXES
            .iter()
            .any(|prefix| id.len() > prefix.len() && id.starts_with(prefix));

    named
        && id.len() <= MAX_THEME_ID
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}

/// Whether a theme is one of the user's own under its id, and small enough to travel.
pub fn is_portable_theme(id: &str, theme: &Value) -> bool {
    is_own_theme(id)
        && theme.get("id").and_then(Value::as_str) == Some(id)
        && theme
            .get("name")
            .and_then(Value::as_str)
            .is_some_and(|name| !name.is_empty())
        && theme.get("colors").is_some_and(Value::is_object)
        && theme.to_string().len() <= MAX_THEME_BYTES
}
