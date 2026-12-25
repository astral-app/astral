use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, PoisonError};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    MARKET_KINDS, ROW_INFO, ROW_LINK, ROW_SWITCH, array, catalog, page, query, row,
    save_settings_soon, search_toolbar, section, store_setting, string, with_settings,
};

use crate::plugins::listing_texts;
use crate::settings::model::{Page, Row};
use crate::support::translations::{tr, tr_with};

pub(super) const ROUTE: &str = "authors";
pub(super) const FOLLOW: &str = "follow-author.";
pub(super) const NOTICE_SWITCH: &str = "switch.follow-notices";

const FOLLOWED: &str = "followed-authors";
const NOTICES: &str = "follow-notices";
const VISITS: &str = "astral::marketplace";
const SEEN: &str = "seen";
const FIRST_SEEN: &str = "first-seen";
const SNAPSHOT: &str = "followed";
const MARKETPLACE_LINK: &str = "astral://settings/marketplace";
const WEEK_SECONDS: i64 = 7 * 24 * 60 * 60;
const NAMED_RELEASES: usize = 3;

static SEEN_BEFORE: Mutex<Option<BTreeSet<String>>> = Mutex::new(None);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    pub key: String,
    pub name: String,
    pub version: String,
    pub authors: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    #[serde(default)]
    pub at: i64,
    #[serde(default)]
    pub authors: BTreeMap<String, BTreeMap<String, String>>,
}

fn author_key(author: &Value) -> String {
    let id = string(author, "id");

    if id.is_empty() {
        string(author, "name").to_lowercase()
    } else {
        id
    }
}

#[optimize(size)]
pub fn listings(packages: &Value) -> Vec<Listing> {
    MARKET_KINDS
        .iter()
        .flat_map(|(kind, _)| {
            array(packages, &format!("{kind}s"))
                .into_iter()
                .map(move |package| Listing {
                    key: format!("{kind}.{}", string(&package, "id")),
                    name: listing_texts::name(&package),
                    version: string(&package, "version"),
                    authors: array(&package, "authors")
                        .iter()
                        .map(|author| (author_key(author), string(author, "name")))
                        .collect(),
                })
        })
        .collect()
}

fn remembered<T: DeserializeOwned>(key: &str) -> Option<T> {
    with_settings(None, |settings| settings.get(VISITS, key))
        .and_then(|value| serde_json::from_value(value).ok())
}

fn remember(key: &str, value: Value) {
    if with_settings(false, |settings| settings.set(VISITS, key, value)) {
        save_settings_soon();
    }
}

fn forget(key: &str) {
    let known = with_settings(false, |settings| {
        let known = settings.get(VISITS, key).is_some();
        settings.remove(VISITS, key);

        known
    });

    if known {
        save_settings_soon();
    }
}

#[optimize(size)]
pub(super) fn new_listings(packages: &Value) -> BTreeSet<String> {
    let listed: BTreeSet<String> = listings(packages)
        .into_iter()
        .map(|listing| listing.key)
        .collect();

    if listed.is_empty() {
        return listed;
    }

    let mut before = SEEN_BEFORE.lock().unwrap_or_else(PoisonError::into_inner);
    let stored: Option<BTreeSet<String>> = remembered(SEEN);
    let seen = before.get_or_insert_with(|| stored.clone().unwrap_or_else(|| listed.clone()));
    let known: BTreeSet<String> = stored.iter().flatten().chain(&listed).cloned().collect();

    if stored.as_ref() != Some(&known) {
        remember(SEEN, json!(known));
    }

    listed.difference(seen).cloned().collect()
}

/// When each addon that carries no date of its own first showed up on this phone.
#[optimize(size)]
pub(super) fn first_seen(packages: &Value, kind: &str) -> BTreeMap<String, i64> {
    let mut seen: BTreeMap<String, i64> = remembered(FIRST_SEEN).unwrap_or_default();
    let now = crate::support::bridge::epoch_ms() / 1000;
    let before = seen.len();

    for package in array(packages, &format!("{kind}s")) {
        if package["added"].as_i64().is_none() {
            seen.entry(format!("{kind}.{}", string(&package, "id")))
                .or_insert(now);
        }
    }

    if seen.len() != before {
        remember(FIRST_SEEN, json!(seen));
    }

    seen
}

pub(super) fn followed() -> BTreeSet<String> {
    with_settings(None, |settings| settings.get("astral", FOLLOWED))
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

pub(super) fn by_followed(package: &Value, followed: &BTreeSet<String>) -> bool {
    array(package, "authors")
        .iter()
        .any(|author| followed.contains(&author_key(author)))
}

#[optimize(size)]
pub(super) fn toggle(author: &str) {
    let mut authors = followed();

    if !authors.remove(author) {
        authors.insert(author.to_owned());
    }

    store_setting(FOLLOWED, json!(authors));
}

fn notices() -> bool {
    with_settings(false, |settings| {
        settings.get_boolean("astral", NOTICES, false)
    })
}

pub(super) fn toggle_notices() {
    store_setting(NOTICES, json!(!notices()));
}

pub fn snapshot(listed: &[Listing], followed: &BTreeSet<String>, at: i64) -> Snapshot {
    let mut authors: BTreeMap<String, BTreeMap<String, String>> = followed
        .iter()
        .map(|author| (author.clone(), BTreeMap::new()))
        .collect();

    for listing in listed {
        for (author, _) in &listing.authors {
            if let Some(versions) = authors.get_mut(author) {
                versions.insert(listing.key.clone(), listing.version.clone());
            }
        }
    }

    Snapshot { at, authors }
}

pub fn releases(before: &Snapshot, listed: &[Listing]) -> Vec<String> {
    listed
        .iter()
        .filter(|listing| {
            listing.authors.iter().any(|(author, _)| {
                before
                    .authors
                    .get(author)
                    .is_some_and(|versions| versions.get(&listing.key) != Some(&listing.version))
            })
        })
        .map(|listing| listing.name.clone())
        .collect()
}

fn release_text(names: &[String]) -> String {
    let named = names
        .iter()
        .take(NAMED_RELEASES)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");

    match names.len().saturating_sub(NAMED_RELEASES) {
        0 => named,
        more => tr_with(
            "ASTRAL_FOLLOW_NOTICE_MORE",
            &[("names", named), ("count", more.to_string())],
        ),
    }
}

fn with_new_authors(previous: &Snapshot, current: Snapshot) -> Snapshot {
    let authors = current
        .authors
        .into_iter()
        .map(|(author, versions)| {
            let kept = previous.authors.get(&author).cloned().unwrap_or(versions);
            (author, kept)
        })
        .collect();

    Snapshot {
        at: previous.at,
        authors,
    }
}

pub fn advance(
    previous: Option<Snapshot>,
    listed: &[Listing],
    followed: &BTreeSet<String>,
    now: i64,
) -> (Snapshot, Vec<String>) {
    let current = snapshot(listed, followed, now);

    let Some(previous) = previous else {
        return (current, Vec::new());
    };

    if now >= previous.at && now - previous.at < WEEK_SECONDS {
        return (with_new_authors(&previous, current), Vec::new());
    }

    let known = Snapshot {
        at: previous.at,
        authors: previous
            .authors
            .into_iter()
            .filter(|(author, _)| followed.contains(author))
            .collect(),
    };

    (current, releases(&known, listed))
}

#[optimize(size)]
pub(super) fn announce_releases(now: i64) {
    let followed = followed();

    if !notices() || followed.is_empty() {
        forget(SNAPSHOT);
        return;
    }

    let listed = listings(&catalog());

    if listed.is_empty() {
        return;
    }

    let previous: Option<Snapshot> = remembered(SNAPSHOT);
    let (next, names) = advance(previous.clone(), &listed, &followed, now);

    if previous.as_ref() != Some(&next) {
        remember(SNAPSHOT, json!(next));
    }

    if names.is_empty() {
        return;
    }

    let payload = json!({ "body": release_text(&names), "link": MARKETPLACE_LINK }).to_string();
    crate::app::host::request(crate::app::host::Request::Notify {
        delay_ms: 0,
        title: tr("ASTRAL_FOLLOW_NOTICE_TITLE"),
        payload: &payload,
    });
}

struct Author {
    key: String,
    name: String,
    addons: usize,
}

#[optimize(size)]
fn authors(listed: &[Listing]) -> Vec<Author> {
    let mut found: BTreeMap<&str, Author> = BTreeMap::new();

    for (key, name) in listed.iter().flat_map(|listing| &listing.authors) {
        found
            .entry(key)
            .or_insert_with(|| Author {
                key: key.clone(),
                name: name.clone(),
                addons: 0,
            })
            .addons += 1;
    }

    let mut authors: Vec<Author> = found.into_values().collect();
    authors.sort_by_cached_key(|author| (std::cmp::Reverse(author.addons), author.name.clone()));
    authors
}

fn author_row(author: &Author, following: bool) -> Row {
    let label = if following {
        tr("ASTRAL_UNFOLLOW")
    } else {
        tr("ASTRAL_FOLLOW")
    };

    row(
        &format!("author.{}", author.key),
        &author.name,
        "res://ic_mana_user",
        ROW_INFO,
    )
    .subtitle(tr_with(
        "ASTRAL_AUTHOR_ADDONS",
        &[("count", author.addons.to_string())],
    ))
    .button(format!("{FOLLOW}{}", author.key), label, following)
}

pub(super) fn link_row() -> Row {
    row(
        ROUTE,
        tr("ASTRAL_FOLLOW_AUTHORS"),
        "res://ic_mana_group",
        ROW_LINK,
    )
}

#[optimize(size)]
pub(super) fn model() -> Page {
    let search = query(ROUTE).trim().to_lowercase();
    let followed = followed();
    let listed = authors(&listings(&catalog()));
    let (following, others): (Vec<&Author>, Vec<&Author>) = listed
        .iter()
        .filter(|author| author.name.to_lowercase().contains(&search))
        .partition(|author| followed.contains(&author.key));
    let mut sections = vec![section(
        "",
        vec![
            row(
                NOTICES,
                tr("ASTRAL_FOLLOW_NOTICES"),
                "res://ic_mana_bell",
                ROW_SWITCH,
            )
            .subtitle(tr("ASTRAL_FOLLOW_NOTICES_SUBTITLE"))
            .on(notices()),
        ],
    )];

    for (title, authors, is_followed) in [
        ("ASTRAL_FOLLOWING", following, true),
        ("ASTRAL_AUTHORS", others, false),
    ] {
        if !authors.is_empty() {
            let rows = authors
                .into_iter()
                .map(|author| author_row(author, is_followed))
                .collect();
            sections.push(section(tr(title), rows));
        }
    }

    let mut result = page(tr("ASTRAL_FOLLOW_AUTHORS"), sections);
    result.toolbar = Some(search_toolbar(ROUTE, "ASTRAL_SEARCH_AUTHORS", Vec::new()));
    result
}
