use std::path::{Path, PathBuf};
use std::sync::Mutex;

use astral_base::sqlite_api::{self as sqlite, Bound, Database};
use serde_json::{Value, json};

const SYNC_BATCH: i64 = 5_000;
const SYNC_BATCHES_PER_SEARCH: usize = 4;
pub const MAXIMUM_RESULTS: usize = 100;
const MAXIMUM_TERMS: usize = 16;

const SCHEMA: [&str; 3] = [
    "CREATE VIRTUAL TABLE IF NOT EXISTS documents USING fts5(content, tokenize = 'unicode61 remove_diacritics 2')",
    "CREATE TABLE IF NOT EXISTS sources (k TEXT PRIMARY KEY, document INTEGER NOT NULL, channel_id TEXT, author_id TEXT)",
    "CREATE TABLE IF NOT EXISTS progress (id INTEGER PRIMARY KEY CHECK (id = 1), last_row INTEGER NOT NULL)",
];

const FRESH_ROWS: &str = "CREATE TEMP TABLE fresh AS SELECT rowid AS document, k, json_extract(v, '$.content') AS content, json_extract(v, '$.channel_id') AS channel_id, json_extract(v, '$.author.id') AS author_id FROM phoenix.messages WHERE rowid > ?1 ORDER BY rowid LIMIT ?2";

const SYNC_STEPS: [&str; 4] = [
    "DELETE FROM documents WHERE rowid IN (SELECT sources.document FROM sources JOIN fresh ON fresh.k = sources.k)",
    "INSERT INTO documents (rowid, content) SELECT document, content FROM fresh WHERE content IS NOT NULL AND content != ''",
    "INSERT OR REPLACE INTO sources (k, document, channel_id, author_id) SELECT k, document, channel_id, author_id FROM fresh",
    "INSERT OR REPLACE INTO progress (id, last_row) SELECT 1, max(document) FROM fresh HAVING count(*) > 0",
];

const SEARCH: &str = "SELECT sources.channel_id, sources.author_id, sources.k, json_extract(live.v, '$.content') FROM documents JOIN sources ON sources.document = documents.rowid JOIN phoenix.messages AS live ON live.k = sources.k AND live.rowid = sources.document WHERE documents MATCH ?1 AND (?2 IS NULL OR sources.channel_id = ?2) ORDER BY documents.rowid DESC LIMIT ?3";

struct Index {
    store: PathBuf,
    database: Database,
}

static INDEX: Mutex<Option<Index>> = Mutex::new(None);

fn index_path(directory: &Path, store: &Path) -> PathBuf {
    let owner = store.parent().and_then(Path::file_name).map_or_else(
        || "default".into(),
        |name| name.to_string_lossy().into_owned(),
    );

    directory.join(format!("message-search-{owner}.sqlite"))
}

fn run(database: &Database, sql: &str, values: &[Bound<'_>]) -> Result<(), String> {
    let mut statement = database.prepare_bound(sql, values)?;

    match statement.step() {
        sqlite::ROW | sqlite::DONE => Ok(()),
        _ => Err(database.error()),
    }
}

fn open(directory: &Path, store: &Path) -> Result<Database, String> {
    std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    let path = index_path(directory, store);
    let database = Database::open(
        &path.to_string_lossy(),
        sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE | sqlite::OPEN_URI | sqlite::OPEN_FULLMUTEX,
    )
    .ok_or("could not open the message search index")?;
    database.busy_timeout(200);

    for statement in SCHEMA {
        run(&database, statement, &[])?;
    }

    let phoenix = format!("file:{}?mode=ro", store.display());
    run(
        &database,
        "ATTACH DATABASE ?1 AS phoenix",
        &[Bound::Text(phoenix.as_bytes())],
    )?;

    Ok(database)
}

fn last_row(database: &Database) -> i64 {
    database
        .prepare_bound("SELECT last_row FROM progress WHERE id = 1", &[])
        .ok()
        .and_then(|mut statement| (statement.step() == sqlite::ROW).then(|| statement.integer(0)))
        .unwrap_or(0)
}

fn sync_batch(database: &Database) -> Result<bool, String> {
    let before = last_row(database);
    run(database, "DROP TABLE IF EXISTS temp.fresh", &[])?;
    run(
        database,
        FRESH_ROWS,
        &[Bound::Integer(before), Bound::Integer(SYNC_BATCH)],
    )?;
    run(database, "BEGIN", &[])?;

    for step in SYNC_STEPS {
        if let Err(error) = run(database, step, &[]) {
            let _ = run(database, "ROLLBACK", &[]);
            return Err(error);
        }
    }

    run(database, "COMMIT", &[])?;
    Ok(last_row(database) > before)
}

fn sync(database: &Database) -> Result<(), String> {
    for _ in 0..SYNC_BATCHES_PER_SEARCH {
        if !sync_batch(database)? {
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
) -> Result<Vec<Value>, String> {
    let Some(expression) = match_expression(query) else {
        return Ok(Vec::new());
    };
    let mut guard = INDEX
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if guard.as_ref().is_none_or(|index| index.store != store) {
        *guard = Some(Index {
            store: store.to_owned(),
            database: open(directory, store)?,
        });
    }

    let database = &guard
        .as_ref()
        .ok_or("message search index missing")?
        .database;
    sync(database)?;
    results(database, &expression, channel, limit)
}

pub fn search(
    directory: &Path,
    query: &str,
    channel: Option<&str>,
    limit: usize,
) -> Result<Vec<Value>, String> {
    let store = crate::cache::store_path().ok_or("Discord's message cache is not open yet")?;

    search_in(directory, &store, query, channel, limit)
}
