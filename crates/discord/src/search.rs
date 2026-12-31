use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use astral_base::sqlite_api::{self as sqlite, Bound, Database};
use serde_json::{Value, json};

const SYNC_BATCH: i64 = 5_000;
const SYNC_BATCHES_PER_SEARCH: usize = 4;
pub const MAXIMUM_RESULTS: usize = 100;
const MAXIMUM_TERMS: usize = 16;
const LAYOUT: i64 = 2;
const FILE_PREFIX: &str = "message-search-";
const FILE_SUFFIX: &str = ".sqlite";
const JOURNAL_SUFFIX: &str = "-journal";

const SCHEMA: [&str; 3] = [
    "CREATE VIRTUAL TABLE IF NOT EXISTS documents USING fts5(content, tokenize = 'unicode61 remove_diacritics 2')",
    "CREATE TABLE IF NOT EXISTS sources (document INTEGER PRIMARY KEY, k TEXT NOT NULL, channel_id TEXT, author_id TEXT)",
    "CREATE TEMP TABLE IF NOT EXISTS picked (document INTEGER PRIMARY KEY)",
];

const ERASE_FREED_PAGES: &str = "PRAGMA main.secure_delete = ON";

const ERASE_DELETED_TERMS: &str =
    "INSERT INTO documents (documents, rank) VALUES ('secure-delete', 1)";

const REWRITE_TERMS: &str = "INSERT INTO documents (documents) VALUES ('optimize')";

const PICK_GONE: &str = "INSERT INTO picked SELECT document FROM sources WHERE NOT EXISTS (SELECT 1 FROM phoenix.messages AS live WHERE live.k = sources.k AND live.rowid = sources.document)";
const PICK_MISSING: &str = "INSERT INTO picked SELECT live.rowid FROM phoenix.messages AS live WHERE NOT EXISTS (SELECT 1 FROM sources WHERE sources.document = live.rowid) ORDER BY +live.rowid DESC LIMIT ?1";
const CLEAR_PICKED: &str = "DELETE FROM picked";

const DROP_PICKED: [&str; 2] = [
    "DELETE FROM documents WHERE rowid IN (SELECT document FROM picked)",
    "DELETE FROM sources WHERE document IN (SELECT document FROM picked)",
];

const ADD_PICKED: [&str; 2] = [
    "INSERT INTO documents (rowid, content) SELECT live.rowid, json_extract(live.v, '$.content') FROM picked JOIN phoenix.messages AS live ON live.rowid = picked.document WHERE json_extract(live.v, '$.content') != ''",
    "INSERT INTO sources (document, k, channel_id, author_id) SELECT live.rowid, live.k, json_extract(live.v, '$.channel_id'), json_extract(live.v, '$.author.id') FROM picked JOIN phoenix.messages AS live ON live.rowid = picked.document",
];

const SEARCH: &str = "SELECT sources.channel_id, sources.author_id, sources.k, json_extract(live.v, '$.content') FROM documents JOIN sources ON sources.document = documents.rowid JOIN phoenix.messages AS live ON live.k = sources.k AND live.rowid = sources.document WHERE documents MATCH ?1 AND (?2 IS NULL OR sources.channel_id = ?2) ORDER BY documents.rowid DESC LIMIT ?3";

struct Index {
    store: PathBuf,
    database: Database,
    erases_terms: bool,
    synced_version: Option<i64>,
}

pub struct Found {
    pub messages: Vec<Value>,
    pub catching_up: bool,
}

static INDEX: Mutex<Option<Index>> = Mutex::new(None);

fn held_index() -> MutexGuard<'static, Option<Index>> {
    INDEX
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn index_path(directory: &Path, store: &Path) -> PathBuf {
    let owner = store.parent().and_then(Path::file_name).map_or_else(
        || "default".into(),
        |name| name.to_string_lossy().into_owned(),
    );

    directory.join(format!("{FILE_PREFIX}{owner}{FILE_SUFFIX}"))
}

fn owner_of(index: &Path) -> Option<&str> {
    index
        .file_name()?
        .to_str()?
        .strip_prefix(FILE_PREFIX)?
        .strip_suffix(FILE_SUFFIX)
}

fn remove_index(path: &Path) -> std::io::Result<()> {
    let mut journal = path.as_os_str().to_owned();
    journal.push(JOURNAL_SUFFIX);
    let _ = std::fs::remove_file(journal);

    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Deletes the search indexes of accounts whose message store no longer exists.
pub fn forget_gone_accounts(directory: &Path) {
    if let Some(stores) = crate::cache::stores_directory() {
        forget_gone_accounts_in(directory, &stores);
    }
}

/// Does the same for the message stores in the given folder.
pub fn forget_gone_accounts_in(directory: &Path, stores: &Path) {
    if !stores.is_dir() {
        return;
    }

    let mut held = held_index();

    for file in std::fs::read_dir(directory).into_iter().flatten().flatten() {
        let path = file.path();

        let Some(store) = owner_of(&path).map(|owner| stores.join(owner)) else {
            continue;
        };

        if !matches!(store.try_exists(), Ok(false)) {
            continue;
        }

        if held
            .as_ref()
            .is_some_and(|index| index.store.starts_with(&store))
        {
            *held = None;
        }

        if let Err(error) = remove_index(&path) {
            astral_base::log::write_host(&format!(
                "Failed to delete the message search index of a removed account: {error}"
            ));
        }
    }
}

fn run(database: &Database, sql: &str, values: &[Bound<'_>]) -> Result<(), String> {
    let mut statement = database.prepare_bound(sql, values)?;

    match statement.step() {
        sqlite::ROW | sqlite::DONE => Ok(()),
        _ => Err(database.error()),
    }
}

fn number(database: &Database, sql: &str) -> Option<i64> {
    let mut statement = database.prepare_bound(sql, &[]).ok()?;

    (statement.step() == sqlite::ROW).then(|| statement.integer(0))
}

fn open_file(path: &Path) -> Result<Database, String> {
    let database = Database::open(
        &path.to_string_lossy(),
        sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE | sqlite::OPEN_URI | sqlite::OPEN_FULLMUTEX,
    )
    .ok_or("could not open the message search index")?;
    database.busy_timeout(200);

    Ok(database)
}

fn open_current_layout(path: &Path) -> Result<Database, String> {
    if path.exists() {
        let database = open_file(path)?;

        if number(&database, "PRAGMA main.user_version") == Some(LAYOUT) {
            return Ok(database);
        }

        drop(database);
        remove_index(path).map_err(|error| error.to_string())?;
    }

    let database = open_file(path)?;
    run(
        &database,
        &format!("PRAGMA main.user_version = {LAYOUT}"),
        &[],
    )?;

    Ok(database)
}

fn open(directory: &Path, store: &Path) -> Result<Index, String> {
    std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    let database = open_current_layout(&index_path(directory, store))?;
    run(&database, ERASE_FREED_PAGES, &[])?;

    for statement in SCHEMA {
        run(&database, statement, &[])?;
    }

    let phoenix = format!("file:{}?mode=ro", store.display());
    run(
        &database,
        "ATTACH DATABASE ?1 AS phoenix",
        &[Bound::Text(phoenix.as_bytes())],
    )?;

    Ok(Index {
        store: store.to_owned(),
        erases_terms: run(&database, ERASE_DELETED_TERMS, &[]).is_ok(),
        database,
        synced_version: None,
    })
}

fn pick(database: &Database, sql: &str, values: &[Bound<'_>]) -> Result<i64, String> {
    run(database, CLEAR_PICKED, &[])?;
    run(database, sql, values)?;

    Ok(database.changes())
}

fn drop_gone(index: &Index) -> Result<(), String> {
    if pick(&index.database, PICK_GONE, &[])? == 0 {
        return Ok(());
    }

    for step in DROP_PICKED {
        run(&index.database, step, &[])?;
    }

    if index.erases_terms {
        return Ok(());
    }

    run(&index.database, REWRITE_TERMS, &[])
}

fn add_newest_missing(database: &Database) -> Result<i64, String> {
    let picked = pick(database, PICK_MISSING, &[Bound::Integer(SYNC_BATCH)])?;

    if picked > 0 {
        for step in ADD_PICKED {
            run(database, step, &[])?;
        }
    }

    Ok(picked)
}

fn sync_batch(index: &Index) -> Result<bool, String> {
    let database = &index.database;
    run(database, "BEGIN", &[])?;

    let added = drop_gone(index)
        .and_then(|()| add_newest_missing(database))
        .and_then(|added| run(database, "COMMIT", &[]).map(|()| added));

    if added.is_err() {
        let _ = run(database, "ROLLBACK", &[]);
    }

    added.map(|added| added == SYNC_BATCH)
}

fn sync(index: &mut Index) -> Result<(), String> {
    let version = number(&index.database, "PRAGMA phoenix.data_version");

    if version.is_some() && index.synced_version == version {
        return Ok(());
    }

    index.synced_version = None;

    for _ in 0..SYNC_BATCHES_PER_SEARCH {
        if !sync_batch(index)? {
            index.synced_version = version;
            break;
        }
    }

    Ok(())
}

pub fn match_expression(query: &str) -> Option<String> {
    let terms: Vec<String> = query
        .split_whitespace()
        .take(MAXIMUM_TERMS)
        .map(|term| term.replace('"', "\"\""))
        .filter(|term| !term.is_empty())
        .collect();
    let (last, rest) = terms.split_last()?;
    let mut parts: Vec<String> = rest.iter().map(|term| format!("\"{term}\"")).collect();
    parts.push(format!("\"{last}\"*"));

    Some(parts.join(" "))
}

fn message_id(key: &str) -> String {
    key.split_once(':')
        .map(|(_, message)| message.trim_start_matches('0').to_owned())
        .unwrap_or_default()
}

fn results(
    database: &Database,
    expression: &str,
    channel: Option<&str>,
    limit: usize,
) -> Result<Vec<Value>, String> {
    let channel_bound = channel.map_or(Bound::Null, |channel| Bound::Text(channel.as_bytes()));
    let mut statement = database.prepare_bound(
        SEARCH,
        &[
            Bound::Text(expression.as_bytes()),
            channel_bound,
            Bound::Integer(limit.min(MAXIMUM_RESULTS) as i64),
        ],
    )?;
    let mut found = Vec::new();

    loop {
        match statement.step() {
            sqlite::ROW => found.push(json!({
                "channel_id": String::from_utf8_lossy(&statement.text(0)),
                "author_id": String::from_utf8_lossy(&statement.text(1)),
                "message_id": message_id(&String::from_utf8_lossy(&statement.text(2))),
                "content": String::from_utf8_lossy(&statement.text(3)),
            })),
            sqlite::DONE => return Ok(found),
            _ => return Err(database.error()),
        }
    }
}

pub fn search_in(
    directory: &Path,
    store: &Path,
    query: &str,
    channel: Option<&str>,
    limit: usize,
) -> Result<Found, String> {
    let Some(expression) = match_expression(query) else {
        return Ok(Found {
            messages: Vec::new(),
            catching_up: false,
        });
    };

    let mut held = held_index();

    if held.as_ref().is_none_or(|index| index.store != store) {
        *held = Some(open(directory, store)?);
    }

    let index = held.as_mut().ok_or("message search index missing")?;
    sync(index)?;

    Ok(Found {
        messages: results(&index.database, &expression, channel, limit)?,
        catching_up: index.synced_version.is_none(),
    })
}

pub fn search(
    directory: &Path,
    query: &str,
    channel: Option<&str>,
    limit: usize,
) -> Result<Found, String> {
    let store = crate::cache::store_path().ok_or("Discord's message cache is not open yet")?;

    search_in(directory, &store, query, channel, limit)
}
