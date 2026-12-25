use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::support::crypto::{hex, sha256};
use crate::support::files::{read_text, write_atomically};
use crate::support::locale::best_locale;
use crate::support::log::{ERROR, log};
use crate::support::toml_json;
use crate::support::translations::chosen_locale;

pub const FOLDER: &str = "languages";
pub const LIMIT: usize = 256 << 10;
const ENGLISH: &str = "en-US";
const NAME_LIMIT: usize = 80;
const DESCRIPTION_LIMIT: usize = 600;
const SAVED: &str = "catalog/languages.json";

/// What an addon is called and does, in the language astral shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Texts {
    pub name: String,
    pub description: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Source {
    digest: String,
    texts: BTreeMap<String, Texts>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Shown {
    locale: String,
    sources: BTreeMap<String, Source>,
}

static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);

/// The language file a catalog offers for the language astral shows, and the digest its signed index gives.
#[optimize(size)]
pub fn offered(catalog: &Value, locale: &str) -> Option<(String, String)> {
    let listed = catalog.pointer("/astral/languages")?.as_object()?;
    let available: Vec<String> = listed
        .keys()
        .map(String::as_str)
        .chain([ENGLISH])
        .filter(|name| {
            name.bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
        .map(str::to_owned)
        .collect();
    let chosen = best_locale(&available, &[locale.to_owned()])?;
    let digest = listed.get(&chosen)?.as_str()?.to_owned();

    Some((format!("{FOLDER}/{chosen}.toml"), digest))
}

#[optimize(size)]
fn shortened(value: &Value, field: &str, limit: usize) -> String {
    value[field]
        .as_str()
        .unwrap_or_default()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(limit)
        .collect()
}

#[optimize(size)]
pub fn parse(contents: &[u8], digest: &str) -> Option<BTreeMap<String, Texts>> {
    if hex(&sha256(contents)) != digest {
        return None;
    }

    let parsed = toml_json::parse(std::str::from_utf8(contents).ok()?)?;

    Some(
        parsed
            .as_object()?
            .iter()
            .map(|(id, entry)| {
                let texts = Texts {
                    name: shortened(entry, "name", NAME_LIMIT),
                    description: shortened(entry, "description", DESCRIPTION_LIMIT),
                };

                (id.clone(), texts)
            })
            .collect(),
    )
}

#[optimize(size)]
fn saved_path(state: &Path) -> PathBuf {
    state.join(SAVED)
}

#[optimize(size)]
fn saved(state: &Path) -> Shown {
    read_text(&saved_path(state))
        .and_then(|text| serde_json::from_slice::<Shown>(&text).ok())
        .filter(|shown| shown.locale == chosen_locale())
        .unwrap_or_default()
}

#[optimize(size)]
fn with_shown<T>(work: impl FnOnce(&Shown) -> T) -> Option<T> {
    let mut shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);

    if shown.is_none() {
        *shown = Some(saved(&super::marketplace::state_folder()?));
    }

    shown.as_ref().map(work)
}

/// Collects the texts of every trusted source, asking only for files that changed.
pub struct Update {
    state: PathBuf,
    locale: &'static str,
    before: Shown,
    after: Shown,
    claimed: BTreeSet<String>,
}

impl Update {
    #[optimize(size)]
    pub fn begin(state: &Path) -> Self {
        let locale = chosen_locale();

        Self {
            state: state.to_owned(),
            locale,
            before: saved(state),
            after: Shown {
                locale: locale.to_owned(),
                sources: BTreeMap::new(),
            },
            claimed: BTreeSet::new(),
        }
    }

    /// Reads one source. It may only name the addons it lists itself, and none that an earlier source lists.
    #[optimize(size)]
    pub fn add(
        &mut self,
        url: &str,
        catalog: &Value,
        lists: &[&str],
        fetch: impl FnOnce(&str) -> Result<Vec<u8>, String>,
    ) {
        let own: BTreeSet<String> = lists
            .iter()
            .filter_map(|list| catalog[*list].as_array())
            .flatten()
            .filter_map(|entry| entry["id"].as_str())
            .filter(|id| !self.claimed.contains(*id))
            .map(str::to_owned)
            .collect();
        self.claimed.extend(own.iter().cloned());

        let Some((file, digest)) = offered(catalog, self.locale) else {
            return;
        };

        let known = self.before.sources.remove(url);

        let mut source = match known {
            Some(known) if known.digest == digest => known,
            known => match self.download(&file, &digest, fetch) {
                Some(texts) => Source { digest, texts },
                None => known.unwrap_or_default(),
            },
        };

        source.texts.retain(|id, _| own.contains(id));
        self.after.sources.insert(url.to_owned(), source);
    }

    #[optimize(size)]
    fn download(
        &self,
        file: &str,
        digest: &str,
        fetch: impl FnOnce(&str) -> Result<Vec<u8>, String>,
    ) -> Option<BTreeMap<String, Texts>> {
        let read = fetch(file).and_then(|contents| {
            parse(&contents, digest).ok_or_else(|| "it does not match the catalog".to_owned())
        });

        read.inspect_err(|failure| {
            log(
                ERROR,
                "marketplace",
                &format!("Failed to load {file}: {failure}"),
            );
        })
        .ok()
    }

    #[optimize(size)]
    pub fn finish(self) {
        if let Ok(text) = serde_json::to_vec(&self.after) {
            let path = saved_path(&self.state);
            let _ = std::fs::create_dir_all(path.parent().unwrap_or(&self.state));
            write_atomically(&path, &text);
        }

        *SHOWN.lock().unwrap_or_else(PoisonError::into_inner) = Some(self.after);
    }
}

#[optimize(size)]
fn translated(entry: &Value, field: impl Fn(&Texts) -> &str) -> Option<String> {
    let id = entry["id"].as_str()?;

    with_shown(|shown| {
        shown
            .sources
            .values()
            .find_map(|source| source.texts.get(id))
            .map(|texts| field(texts).to_owned())
    })
    .flatten()
    .filter(|text| !text.is_empty())
}

/// An addon's name in the language astral shows, or the one its author gave it.
#[optimize(size)]
pub fn name(entry: &Value) -> String {
    translated(entry, |texts| &texts.name)
        .unwrap_or_else(|| entry["name"].as_str().unwrap_or_default().to_owned())
}

/// An addon's description in the language astral shows, or the one its author wrote.
#[optimize(size)]
pub fn description(entry: &Value) -> String {
    translated(entry, |texts| &texts.description)
        .unwrap_or_else(|| entry["description"].as_str().unwrap_or_default().to_owned())
}

/// The shown description with the author's own words after it, so a search finds an addon in both languages.
#[optimize(size)]
pub fn searchable(entry: &Value) -> String {
    let shown = description(entry);
    let original = |field: &str| entry[field].as_str().unwrap_or_default().to_owned();
    let mut words = vec![shown.clone()];

    if original("description") != shown {
        words.push(original("description"));
    }

    if original("name") != name(entry) {
        words.push(original("name"));
    }

    words.join(" ")
}
