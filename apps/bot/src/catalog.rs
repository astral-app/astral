use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use astral_search_rank::{Entry, popularity, rank_scored};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
use tokio::sync::Mutex;

use crate::Error;

const ADDRESS: &str = "https://astral.llc/catalog/index.toml";
const SIGNATURE: &str = "https://astral.llc/catalog/index.toml.sig";
const INSTALLS: &str = "https://api.astral.llc/v1/addons/installs";
const KEY: &str = include_str!("../../../keys/plugin-signing.pub");
const PAGES: &str = "https://astral.llc/addons";
const FRESH: Duration = Duration::from_secs(30 * 60);
const KINDS: [(&str, &str); 8] = [
    ("plugins", "Plugin"),
    ("themes", "Theme"),
    ("shaders", "Shader"),
    ("icon-packs", "Icon pack"),
    ("emoji-packs", "Emoji pack"),
    ("font-packs", "Font pack"),
    ("sound-packs", "Sound pack"),
    ("bundles", "Bundle"),
];

/// Who made an addon.
#[derive(Clone, Debug, Deserialize)]
pub struct Author {
    pub name: String,
}

/// An addon as the marketplace lists it.
#[derive(Clone, Debug, Deserialize)]
pub struct Addon {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub version: String,
    #[serde(default)]
    pub authors: Vec<Author>,
    #[serde(default)]
    pub updated: i64,
    #[serde(skip)]
    pub kind: &'static str,
    #[serde(skip)]
    pub installs: u64,
}

impl Addon {
    /// The addon's page on the website.
    pub fn page(&self) -> String {
        format!("{PAGES}/{}", self.id)
    }

    /// Everyone who made it, separated by commas.
    pub fn makers(&self) -> String {
        let names: Vec<&str> = self
            .authors
            .iter()
            .map(|author| author.name.as_str())
            .collect();

        names.join(", ")
    }
}

/// Reads the signed catalog's addons; an entry the bot can't read is left out.
pub fn parse(text: &str) -> Result<Vec<Addon>, toml::de::Error> {
    let mut document: toml::Table = toml::from_str(text)?;
    let mut addons = Vec::new();

    for (key, kind) in KINDS {
        let Some(toml::Value::Array(entries)) = document.remove(key) else {
            continue;
        };

        addons.extend(entries.into_iter().filter_map(|entry| {
            let addon: Addon = entry.try_into().ok()?;

            Some(Addon { kind, ..addon })
        }));
    }

    Ok(addons)
}

/// Checks astral's signature on the catalog, so nobody in between can change what the bot recommends.
pub fn is_signed(catalog: &[u8], signature: &str) -> bool {
    let key = STANDARD
        .decode(KEY.trim())
        .ok()
        .and_then(|key| <[u8; 32]>::try_from(key).ok())
        .and_then(|key| VerifyingKey::from_bytes(&key).ok());
    let signature = STANDARD
        .decode(signature.trim())
        .ok()
        .and_then(|bytes| Signature::from_slice(&bytes).ok());

    key.zip(signature)
        .is_some_and(|(key, signature)| key.verify_strict(catalog, &signature).is_ok())
}

/// The addons that match what someone typed, in the order the marketplace shows them.
pub fn search<'a>(addons: &'a [Addon], typed: &str) -> Vec<&'a Addon> {
    if let Some(addon) = addons.iter().find(|addon| addon.id == typed.trim()) {
        return vec![addon];
    }

    let makers: Vec<String> = addons.iter().map(Addon::makers).collect();
    let entries: Vec<Entry> = addons
        .iter()
        .zip(&makers)
        .map(|(addon, makers)| Entry {
            name: &addon.name,
            id: &addon.id,
            description: &addon.description,
            authors: makers,
            popularity: popularity(addon.installs, None),
        })
        .collect();

    rank_scored(typed, &entries, &|_| 0.0)
        .into_iter()
        .map(|index| &addons[index])
        .collect()
}

type Kept = Option<(Instant, Arc<[Addon]>)>;

/// The marketplace's catalog, fetched again when it is older than half an hour.
#[derive(Default)]
pub struct Catalog {
    client: reqwest::Client,
    kept: Mutex<Kept>,
}

impl Catalog {
    /// The addons, or the last ones known when the website doesn't answer.
    pub async fn addons(&self) -> Result<Arc<[Addon]>, Error> {
        let mut kept = self.kept.lock().await;

        if let Some((at, addons)) = &*kept
            && at.elapsed() < FRESH
        {
            return Ok(addons.clone());
        }

        match self.fetch().await {
            Ok(addons) => {
                let addons: Arc<[Addon]> = addons.into();
                *kept = Some((Instant::now(), addons.clone()));

                Ok(addons)
            }
            Err(error) => match &*kept {
                Some((_, addons)) => Ok(addons.clone()),
                None => Err(error),
            },
        }
    }

    async fn read(&self, address: &str) -> Result<String, Error> {
        let answer = self.client.get(address).send().await?.error_for_status()?;

        Ok(answer.text().await?)
    }

    async fn installs(&self) -> Result<HashMap<String, u64>, Error> {
        Ok(serde_json::from_str(&self.read(INSTALLS).await?)?)
    }

    async fn fetch(&self) -> Result<Vec<Addon>, Error> {
        let catalog = self.read(ADDRESS).await?;

        if !is_signed(catalog.as_bytes(), &self.read(SIGNATURE).await?) {
            return Err("The catalog doesn't carry astral's signature.".into());
        }

        let installs = self.installs().await.unwrap_or_default();

        Ok(parse(&catalog)?
            .into_iter()
            .map(|addon| Addon {
                installs: installs.get(&addon.id).copied().unwrap_or(0),
                ..addon
            })
            .collect())
    }
}
