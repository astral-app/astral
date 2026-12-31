//! What of a document syncs. The service settles the documents it can read, and the phone those it seals.

use std::collections::{BTreeMap, HashSet};

use crate::{
    BUNDLES, Bucket, CORE_BUCKET, Document, Install, KINDS, KindDocument, LOCAL_BUCKET_PREFIX,
    MAX_DOCUMENT_BYTES, MAX_INSTALLS, MAX_STORAGE_BYTES, MAX_STORAGE_STORE_BYTES, MAX_THEMES,
    MAX_THEMES_BYTES, Stores, Themes, applied_parts, byte_length, is_portable_theme, is_refused,
    is_too_deep, settle_store, used_parts,
};

const STORAGE_KEY_MAX_LENGTH: usize = 64;
const MAX_STORES: usize = 1000;
const THEMES: &str = "themes";

pub type Normalize = fn(&str) -> Option<String>;

#[derive(Debug, PartialEq)]
pub struct TooLarge(pub String);

pub fn is_sync_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
}

fn strip_installs(
    kind: &str,
    input: Option<&KindDocument>,
    normalize: Normalize,
) -> Result<Vec<Install>, TooLarge> {
    let mut installs: Vec<Install> = Vec::new();

    for install in input
        .map(|kind| kind.installs.as_slice())
        .unwrap_or_default()
    {
        let Some(url) = normalize(&install.url).filter(|_| is_sync_id(&install.id)) else {
            continue;
        };

        installs.retain(|existing| existing.id != install.id);
        installs.push(Install {
            id: install.id.clone(),
            url,
            enabled: install.enabled,
        });
    }

    if installs.len() > MAX_INSTALLS {
        return Err(TooLarge(format!(
            "Sync fits up to {MAX_INSTALLS} {kind}. This device has {}.",
            installs.len()
        )));
    }

    Ok(installs)
}

fn strip_applied(
    kind: &str,
    applied: Option<&str>,
    installs: &[Install],
    themes: Option<&Themes>,
) -> Option<String> {
    let applied = applied.filter(|_| kind != "plugins")?;

    if kind == BUNDLES {
        return strip_used_parts(applied, installs);
    }

    let own = kind == THEMES && themes.is_some_and(|themes| themes.contains_key(applied));

    (own || installs.iter().any(|install| install.id == applied)).then(|| applied.to_owned())
}

fn strip_used_parts(applied: &str, installs: &[Install]) -> Option<String> {
    let mut parts = used_parts(Some(applied));
    parts.retain(|part, bundle| {
        KINDS.contains(&format!("{part}s").as_str())
            && installs.iter().any(|install| &install.id == bundle)
    });

    applied_parts(&parts)
}

fn own_settings(name: &str, store: &Bucket) -> Bucket {
    store
        .iter()
        .filter(|(key, _)| !(name == CORE_BUCKET && is_refused(key)))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

fn is_synced_store(name: &str, install_ids: &HashSet<String>) -> bool {
    if name.starts_with(LOCAL_BUCKET_PREFIX) || KINDS.contains(&name) {
        return false;
    }

    name == CORE_BUCKET || install_ids.contains(name)
}

fn install_ids(addons: &BTreeMap<String, KindDocument>) -> HashSet<String> {
    addons
        .values()
        .flat_map(|kind| kind.installs.iter().map(|install| install.id.clone()))
        .collect()
}

/// The part of a document that syncs, or what is too large in it. `normalize` answers the form an install link is
/// stored in, or nothing for one that does not sync.
pub fn strip_document(input: &Document, normalize: Normalize) -> Result<Document, TooLarge> {
    let themes = input.themes.as_ref().map(strip_themes).transpose()?;
    let mut addons = BTreeMap::new();

    for kind in KINDS {
        let given = input.addons.get(kind);
        let installs = strip_installs(kind, given, normalize)?;
        let applied = strip_applied(
            kind,
            given.and_then(|kind| kind.applied.as_deref()),
            &installs,
            themes.as_ref(),
        );
        addons.insert(kind.to_owned(), KindDocument { installs, applied });
    }

    if addons.get(BUNDLES) == Some(&KindDocument::default()) {
        addons.remove(BUNDLES);
    }

    let install_ids = install_ids(&addons);
    let settings = input
        .settings
        .iter()
        .take(MAX_STORES)
        .filter(|(name, _)| name.len() <= 256 && is_synced_store(name, &install_ids))
        .filter_map(|(name, store)| {
            let settled = settle_store(&own_settings(name, store), None);
            (!settled.store.is_empty()).then(|| (name.clone(), settled.store))
        })
        .collect();

    let mut document = Document {
        addons,
        settings,
        storage: None,
        themes: None,
    };

    if byte_length(&document) > MAX_DOCUMENT_BYTES {
        return Err(TooLarge("The Sync document is too large.".into()));
    }

    document.storage = input
        .storage
        .as_ref()
        .map(|storage| strip_storage(storage, &document))
        .transpose()?;
    document.themes = themes;

    Ok(document)
}

fn strip_themes(themes: &Themes) -> Result<Themes, TooLarge> {
    let stripped: Themes = themes
        .iter()
        .filter(|(id, theme)| is_portable_theme(id, theme) && !is_too_deep(theme))
        .map(|(id, theme)| (id.clone(), theme.clone()))
        .collect();

    if stripped.len() > MAX_THEMES || byte_length(&stripped) > MAX_THEMES_BYTES {
        return Err(TooLarge("Your own themes are too large to sync.".into()));
    }

    Ok(stripped)
}

pub fn strip_storage(storage: &Stores, document: &Document) -> Result<Stores, TooLarge> {
    let mut stripped = Stores::new();

    for (plugin, store) in storage {
        let installed = document
            .addons
            .get("plugins")
            .is_some_and(|kind| kind.installs.iter().any(|install| &install.id == plugin));

        if !installed {
            continue;
        }

        let store: Bucket = store
            .iter()
            .filter(|(key, value)| key.len() <= STORAGE_KEY_MAX_LENGTH && !value.is_null())
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();

        if byte_length(&store) > MAX_STORAGE_STORE_BYTES {
            return Err(TooLarge(format!("The data {plugin} saved is too large.")));
        }

        if !store.is_empty() {
            stripped.insert(plugin.clone(), store);
        }
    }

    if byte_length(&stripped) > MAX_STORAGE_BYTES {
        return Err(TooLarge("The data plugins saved is too large.".into()));
    }

    Ok(stripped)
}

/// The stores of settings that do not fit as they were sent, for addons the document keeps.
pub fn unfit_settings(sent: &Document, document: &Document) -> Vec<String> {
    let install_ids = install_ids(&document.addons);

    sent.settings
        .iter()
        .take(MAX_STORES)
        .filter(|(name, _)| name.len() <= 256 && is_synced_store(name, &install_ids))
        .filter(|(name, store)| {
            !settle_store(&own_settings(name, store), None)
                .left_out
                .is_empty()
        })
        .map(|(name, _)| name.clone())
        .collect()
}

/// Keeps the stored copy of settings that do not fit, so no other phone reads them as deleted.
pub fn keep_settings(
    document: &mut Document,
    sent: &Document,
    stored: &Document,
    unfit: &[String],
) -> Result<(), TooLarge> {
    for name in unfit {
        let own = own_settings(name, &sent.settings[name]);
        let settled = settle_store(&own, stored.settings.get(name));

        if settled.store.is_empty() {
            document.settings.remove(name);
        } else {
            document.settings.insert(name.clone(), settled.store);
        }
    }

    if byte_length(&(&document.addons, &document.settings)) > MAX_DOCUMENT_BYTES {
        return Err(TooLarge("The Sync document is too large.".into()));
    }

    Ok(())
}

/// The document a phone seals and the settings it leaves as they were, by the rules the service applies to the
/// documents it can read.
pub fn settle(
    sent: &Document,
    stored: &Document,
    normalize: Normalize,
) -> Result<(Document, Vec<String>), TooLarge> {
    let mut document = strip_document(sent, normalize)?;
    let unfit = unfit_settings(sent, &document);
    keep_settings(&mut document, sent, stored, &unfit)?;
    document.storage.get_or_insert_default();
    document.themes.get_or_insert_default();

    Ok((document, unfit))
}
