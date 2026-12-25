use std::collections::{BTreeMap, HashSet};

use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Database, Method, Request, Response, Result, RouteContext, Router, Url};

use crate::account::{caller, signed_out};
use crate::api::{self, bearer_token, error, hex_sha256, now_ms};

pub use astral_sync_format::{
    Bucket, Document, Install, KINDS, KindDocument, State, Stores, Themes,
};

pub use astral_sync_format::{
    CORE_BUCKET, LOCAL_BUCKET_PREFIX, MAX_DOCUMENT_BYTES, MAX_INSTALLS, MAX_STORAGE_BYTES,
    MAX_STORAGE_STORE_BYTES, MAX_STORE_BYTES, MAX_THEMES, MAX_THEMES_BYTES, SETTINGS_MAX_DEPTH,
    URL_MAX_LENGTH,
};

use astral_sync_format::{
    BUNDLES, Put, applied_parts, byte_length, is_own_theme, is_portable_theme, is_refused,
    is_too_deep, settle_store, used_parts,
};

const STORAGE_KEY_MAX_LENGTH: usize = 64;
const MAX_STORES: usize = 1000;
const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
const THEMES: &str = "themes";
const DATABASE: &str = "INSTALLS";

const READ_DOCUMENT: &str =
    "SELECT revision, document, updated_at FROM sync_documents WHERE account_id = ?1";

const INSERT_DOCUMENT: &str = "INSERT INTO sync_documents (account_id, revision, document, updated_at) VALUES (?1, ?2, ?3, ?4) \
     ON CONFLICT (account_id) DO NOTHING";

const UPDATE_DOCUMENT: &str = "UPDATE sync_documents SET revision = ?2, document = ?3, updated_at = ?4 WHERE account_id = ?1 AND revision = ?5";
const DELETE_DOCUMENT: &str = "DELETE FROM sync_documents WHERE account_id = ?1";

const REMEMBER_DELETION: &str = "INSERT INTO sync_deletions (account_id, token_hash, deleted_at) VALUES (?1, ?2, ?3) \
     ON CONFLICT (account_id) DO UPDATE SET token_hash = excluded.token_hash, deleted_at = excluded.deleted_at";

const READ_DELETION: &str = "SELECT sync_deletions.deleted_at FROM sync_deletions \
     JOIN sessions ON sessions.account_id = sync_deletions.account_id \
     WHERE sync_deletions.account_id = ?1 AND sessions.token_hash = ?2 \
     AND sessions.token_hash <> sync_deletions.token_hash AND sessions.created_at <= sync_deletions.deleted_at";

const FORGET_DELETION: &str = "DELETE FROM sync_deletions WHERE account_id = ?1";

const DELETED_ELSEWHERE: &str = "The cloud data was deleted on another device, so nothing was uploaded. \
     To sync this device again, sign out of the astral cloud and sign in again.";

#[derive(Deserialize)]
struct Row {
    revision: f64,
    document: String,
    updated_at: f64,
}

#[derive(Debug, PartialEq)]
pub struct TooLarge(pub String);

pub fn empty_document() -> Document {
    Document {
        storage: Some(Stores::new()),
        themes: Some(Themes::new()),
        ..Document::empty()
    }
}

pub fn is_sync_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
}

pub fn normalize_install_url(raw: &str) -> Option<String> {
    let mut url = Url::parse(raw).ok()?;

    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }

    url.set_username("").ok()?;
    url.set_password(None).ok()?;
    url.set_fragment(None);
    let href = url.to_string();

    (href.len() <= URL_MAX_LENGTH).then_some(href)
}

fn strip_installs(
    kind: &str,
    input: Option<&KindDocument>,
) -> std::result::Result<Vec<Install>, TooLarge> {
    let mut installs: Vec<Install> = Vec::new();

    for install in input
        .map(|kind| kind.installs.as_slice())
        .unwrap_or_default()
    {
        let Some(url) = normalize_install_url(&install.url).filter(|_| is_sync_id(&install.id))
        else {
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

pub fn strip_document(input: &Document) -> std::result::Result<Document, TooLarge> {
    let themes = input.themes.as_ref().map(strip_themes).transpose()?;
    let mut addons = BTreeMap::new();

    for kind in KINDS {
        let given = input.addons.get(kind);
        let installs = strip_installs(kind, given)?;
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

fn strip_themes(themes: &Themes) -> std::result::Result<Themes, TooLarge> {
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

fn strip_storage(storage: &Stores, document: &Document) -> std::result::Result<Stores, TooLarge> {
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
) -> std::result::Result<(), TooLarge> {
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

/// Keeps what plugins saved when a client too old to know about it uploads a document.
pub fn keep_storage(
    document: &mut Document,
    stored: Option<&Stores>,
) -> std::result::Result<(), TooLarge> {
    if document.storage.is_none() {
        document.storage = Some(match stored {
            Some(stored) => strip_storage(stored, document)?,
            None => Stores::new(),
        });
    }

    Ok(())
}

/// Keeps the user's own themes, and the applied one, when a client too old to know about them uploads a document.
pub fn keep_themes(document: &mut Document, stored: &Document) {
    if document.themes.is_some() {
        return;
    }

    document.themes = Some(stored.themes.clone().unwrap_or_default());
    let applied = stored.kind(THEMES).applied.filter(|id| is_own_theme(id));
    let kind = document.kind_mut(THEMES);

    if kind.applied.is_none() {
        kind.applied = applied;
    }
}

/// Keeps the bundles when a client too old to know about them uploads a document. A type it applied an addon of
/// no longer uses a bundle's part.
pub fn keep_bundles(document: &mut Document, stored: &Document) {
    let Some(mut kept) = stored.addons.get(BUNDLES).cloned() else {
        return;
    };

    let mut parts = used_parts(kept.applied.as_deref());
    parts.retain(|part, _| document.kind(&format!("{part}s")).applied.is_none());
    kept.applied = applied_parts(&parts);
    *document.kind_mut(BUNDLES) = kept;
}

pub fn iso_time(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let rest = ms.rem_euclid(86_400_000);
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;

    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };

    let year = year_of_era + era * 400 + i64::from(month <= 2);

    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000
    )
}

fn empty_state() -> State {
    State {
        revision: 0,
        updated_at: None,
        document: empty_document(),
        skipped: Vec::new(),
        deleted: false,
    }
}

fn with_storage(mut document: Document) -> Document {
    document.storage.get_or_insert_default();
    document.themes.get_or_insert_default();
    document
}

async fn read_state(database: &D1Database, account: &str) -> Result<State> {
    let row = database
        .prepare(READ_DOCUMENT)
        .bind(&[account.into()])?
        .first::<Row>(None)
        .await?;

    Ok(row.map_or_else(empty_state, |row| State {
        revision: row.revision as u64,
        updated_at: Some(iso_time(row.updated_at as i64)),
        document: with_storage(
            serde_json::from_str(&row.document).unwrap_or_else(|_| empty_document()),
        ),
        skipped: Vec::new(),
        deleted: false,
    }))
}

async fn save_state(
    database: &D1Database,
    account: &str,
    revision: u64,
    document: Document,
    skipped: Vec<String>,
) -> Result<Option<State>> {
    let now = now_ms();
    let text = serde_json::to_string(&document)?;
    let next = (revision + 1) as f64;

    let statement = if revision == 0 {
        database.prepare(INSERT_DOCUMENT).bind(&[
            account.into(),
            next.into(),
            text.as_str().into(),
            (now as f64).into(),
        ])?
    } else {
        database.prepare(UPDATE_DOCUMENT).bind(&[
            account.into(),
            next.into(),
            text.as_str().into(),
            (now as f64).into(),
            (revision as f64).into(),
        ])?
    };

    let changes = statement
        .run()
        .await?
        .meta()?
        .and_then(|meta| meta.changes)
        .unwrap_or(0);

    Ok((changes > 0).then(|| State {
        revision: revision + 1,
        updated_at: Some(iso_time(now)),
        document,
        skipped,
        deleted: false,
    }))
}

/// Reads an answer about deletions as none while their table does not exist yet.
pub fn before_migration<T: Default>(answer: Result<T>) -> Result<T> {
    match answer {
        Err(failure) if failure.to_string().contains("no such table") => Ok(T::default()),
        answer => answer,
    }
}

/// Whether another session deleted the cloud data after this one began. One opened later chose to sync again.
async fn deleted_elsewhere(database: &D1Database, account: &str, session: &str) -> Result<bool> {
    let found = database
        .prepare(READ_DELETION)
        .bind(&[account.into(), session.into()])?
        .first::<Value>(None)
        .await
        .map(|row| row.is_some());

    before_migration(found)
}

async fn remember_deletion(database: &D1Database, account: &str, session: &str) -> Result<()> {
    let remembered = database
        .prepare(REMEMBER_DELETION)
        .bind(&[account.into(), session.into(), (now_ms() as f64).into()])?
        .run()
        .await
        .map(|_| ());

    before_migration(remembered)
}

async fn forget_deletion(database: &D1Database, account: &str) -> Result<()> {
    let forgotten = database
        .prepare(FORGET_DELETION)
        .bind(&[account.into()])?
        .run()
        .await
        .map(|_| ());

    before_migration(forgotten)
}

async fn handle(mut request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(account) = caller(&context.env, &request).await? else {
        return signed_out();
    };

    let session = hex_sha256(&bearer_token(&request)?.unwrap_or_default());
    let database = context.d1(DATABASE)?;

    match request.method() {
        Method::Get => {
            let mut state = read_state(&database, &account.id).await?;
            state.deleted =
                state.revision == 0 && deleted_elsewhere(&database, &account.id, &session).await?;
            api::ok(&state)
        }
        Method::Put => {
            let body = request.bytes().await?;

            if body.len() > MAX_BODY_BYTES {
                return error(
                    "sync_document_too_large",
                    "The Sync document is too large.",
                    413,
                );
            }

            let Ok(put) = serde_json::from_slice::<Put>(&body) else {
                return error("invalid_request", "Not a Sync document.", 400);
            };

            if put.revision == 0
                && !put.restart
                && deleted_elsewhere(&database, &account.id, &session).await?
            {
                return error("sync_deleted", DELETED_ELSEWHERE, 410);
            }

            let mut document = match strip_document(&put.document) {
                Ok(document) => document,
                Err(TooLarge(message)) => return error("sync_document_too_large", &message, 413),
            };

            let knows_bundles = put.document.addons.contains_key(BUNDLES);

            let unfit = unfit_settings(&put.document, &document);

            if document.storage.is_none()
                || document.themes.is_none()
                || !knows_bundles
                || !unfit.is_empty()
            {
                let stored = read_state(&database, &account.id).await?.document;
                keep_themes(&mut document, &stored);

                if !knows_bundles {
                    keep_bundles(&mut document, &stored);
                }

                let kept = keep_settings(&mut document, &put.document, &stored, &unfit)
                    .and_then(|()| keep_storage(&mut document, stored.storage.as_ref()));

                if let Err(TooLarge(message)) = kept {
                    return error("sync_document_too_large", &message, 413);
                }
            }

            match save_state(&database, &account.id, put.revision, document, unfit).await? {
                Some(state) => {
                    if put.revision == 0 {
                        forget_deletion(&database, &account.id).await?;
                    }

                    api::ok(&state)
                }
                None => error(
                    "sync_conflict",
                    "The Sync document changed. Sync again.",
                    409,
                ),
            }
        }
        Method::Delete => {
            remember_deletion(&database, &account.id, &session).await?;
            let result = database
                .prepare(DELETE_DOCUMENT)
                .bind(&[account.id.as_str().into()])?
                .run()
                .await?;
            let deleted = result.meta()?.and_then(|meta| meta.changes).unwrap_or(0) > 0;
            api::ok(&json!({ "deleted": deleted }))
        }
        _ => error("method_not_allowed", "Use GET, PUT or DELETE.", 405),
    }
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router.on_async("/v1/sync", handle)
}
