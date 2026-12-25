use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Deserialize;
use tokio::sync::Mutex;

use crate::Error;

const ADDRESS: &str = "https://astral.llc/catalog/index.toml";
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

fn rank(addon: &Addon, wanted: &str) -> Option<u8> {
    let name = addon.name.to_lowercase();

    if name == wanted || addon.id == wanted {
        Some(0)
    } else if name.starts_with(wanted) {
        Some(1)
    } else if name.split_whitespace().any(|word| word.starts_with(wanted)) {
        Some(2)
    } else if name.contains(wanted) || addon.id.contains(wanted) {
        Some(3)
    } else if addon.description.to_lowercase().contains(wanted) {
        Some(4)
    } else {
        None
    }
}

/// The addons that match what someone typed, the closest names first.
pub fn search<'a>(addons: &'a [Addon], typed: &str) -> Vec<&'a Addon> {
    let wanted = typed.trim().to_lowercase();
    let mut found: Vec<(u8, &Addon)> = addons
        .iter()
        .filter_map(|addon| rank(addon, &wanted).map(|rank| (rank, addon)))
        .collect();
    found.sort_by_key(|(rank, addon)| (*rank, addon.name.to_lowercase()));

    found.into_iter().map(|(_, addon)| addon).collect()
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

    async fn fetch(&self) -> Result<Vec<Addon>, Error> {
        let answer = self.client.get(ADDRESS).send().await?.error_for_status()?;

        Ok(parse(&answer.text().await?)?)
    }
}
